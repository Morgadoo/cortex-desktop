//! "Always allow" for a chat's tool, and a code task's commands under one approval (change
//! `code-run-in-worktree`, design D3).
//!
//! A code task's `run` that runs in its sandbox (a container or bubblewrap: only the worktree
//! writable, no home folder, no network) asks once per task. The yes is kept as a grant of the
//! task's chat in `chat/grants.json` under [`GRANT`], recorded in the activity log (R6.11) and
//! revoked in Settings → Privacy like any other. What the sandbox does not cover still asks each
//! time: a command with the network on, one that would run on the host, and whatever asks in
//! every mode (a recursive delete, the app's own data).

use std::path::Path;

use cortex_kernel::tool::ChatTool;
use serde_json::Value;

use crate::chat::error::ChatError;
use crate::tools::connectors::bash::{task_sandboxed, ISOLATED_ONLY};
use crate::tools::registry::ApprovalDecision;
use crate::tools::session_scope::SessionScope;

/// The grant's tool name: a code task's sandboxed commands, as one permission.
pub(in crate::chat::turn) const GRANT: &str = "task_commands";

/// Whether "Always allow" in this chat answers the card (R6.11): never for a call that asks in
/// every mode; the caller also leaves out what always asks and what the Decisor raised.
fn granted_here(dir: Option<&Path>, chat: &str, tool: &ChatTool, input: &Value) -> bool {
    super::risk_here(dir, tool, input).is_none()
        && dir.is_some_and(|d| crate::chat::grants::allowed(d, chat, &tool.name))
}

/// "Always allow" on the card: kept for this chat until revoked, and recorded (R6.11). "Once"
/// keeps nothing, except for a code task's sandboxed command (`task`), where any yes covers the
/// task's next ones.
pub(super) fn grant_here(
    dir: Option<&Path>,
    chat: &str,
    tool: &ChatTool,
    said: ApprovalDecision,
    task: bool,
) {
    let Some(dir) = dir else { return };
    if said == ApprovalDecision::Always {
        crate::chat::grants::grant(dir, chat, &tool.name, None);
    }
    if task && said != ApprovalDecision::Deny {
        crate::chat::grants::grant(dir, chat, GRANT, None);
    }
}

/// Whether `tool` is the Shell connector's `run` in a code task whose commands run in its
/// sandbox, offline.
pub(super) async fn sandboxed(tool: &ChatTool, scope: &SessionScope, dir: Option<&Path>) -> bool {
    let (Some(dir), Some("bash"), "run") =
        (dir, tool.connector_id.as_deref(), tool.tool_name.as_str())
    else {
        return false;
    };
    let (scope, dir) = (scope.clone(), dir.to_path_buf());
    tokio::task::spawn_blocking(move || task_sandboxed(&scope, &dir))
        .await
        .unwrap_or(false)
}

/// Whether `input` is a Shell command that only reads (change `dogfood-fixes-1`), which never
/// asks: anywhere in a code task's sandbox (no home folder, no network), and on this computer
/// when it names nothing outside its folder.
pub(super) fn reads_only(tool: &ChatTool, input: &Value, sandboxed: bool) -> bool {
    let command = input.get("command").and_then(Value::as_str);
    match (
        tool.connector_id.as_deref(),
        tool.tool_name.as_str(),
        command,
    ) {
        (Some("bash"), "run", Some(command)) if sandboxed => {
            cortex_kernel::read_only::reads_only(command)
        }
        (Some("bash"), "run", Some(command)) => cortex_kernel::read_only::reads_only_here(command),
        _ => false,
    }
}

/// Whether the call is a code task's sandboxed command, and whether a grant of this chat
/// answers its card: "Always allow" for the tool, the task's one yes for a sandboxed command, or
/// a command that only reads ([`reads_only`]).
/// `open`: nothing that asks in every mode, nor the Decisor, wants the card.
pub(super) async fn granted(
    open: bool,
    dir: Option<&Path>,
    chat: &str,
    tool: &ChatTool,
    input: &Value,
    scope: &SessionScope,
) -> (bool, bool) {
    // A code task's sandboxed command asks once per task.
    let task = sandboxed(tool, scope, dir).await;
    let once = task
        && super::risk_here(dir, tool, input).is_none()
        && dir.is_some_and(|d| crate::chat::grants::allowed(d, chat, GRANT));
    let reading = reads_only(tool, input, task);
    (
        task,
        open && (once || reading || granted_here(dir, chat, tool, input)),
    )
}

/// Whether `tool` is a code task's `run` while the user switched the Shell off: it is offered
/// only because it runs in the task's sandbox (change `sandboxed-background`, D4), so it runs
/// there or not at all, never on this computer.
fn shell_off_in_task(
    registry: &crate::tools::registry::ToolRegistry,
    tool: &ChatTool,
    scope: &SessionScope,
) -> bool {
    tool.connector_id.as_deref() == Some("bash")
        && tool.tool_name == "run"
        && scope
            .roots
            .iter()
            .any(|r| r.shell && r.origin == crate::tools::session_scope::RootOrigin::Worktree)
        && !registry.is_connector_enabled("bash")
}

/// Marks a task's sandboxed command, and a task's `run` with the Shell off, so the connector runs
/// it isolated or not at all; any other call is left as it is.
pub(super) fn isolated_only(
    task: bool,
    registry: &crate::tools::registry::ToolRegistry,
    tool: &ChatTool,
    scope: &SessionScope,
    mut input: Value,
) -> Value {
    let only = task || shell_off_in_task(registry, tool, scope);
    if let (true, Some(map)) = (only, input.as_object_mut()) {
        map.insert(ISOLATED_ONLY.into(), Value::Bool(true));
    }
    input
}

/// The longest a task's command may run, in milliseconds (the Shell connector's own limit).
const COMMAND_MS: u64 = 120_000;

/// A `run_code` call in a code task as the `run` command that does the same in the task's
/// worktree (design D1): the program goes to its interpreter on standard input through a quoted
/// here-document, so the card shows it as written and nothing in it is expanded. Err: what the
/// model is told.
pub(in crate::chat::turn) fn from_run_code(args: &Value) -> Result<Value, ChatError> {
    let code = args
        .get("code")
        .and_then(Value::as_str)
        .filter(|c| !c.trim().is_empty())
        .ok_or_else(|| ChatError::Invalid("Give the code to run.".into()))?;
    let (program, flag, stdin) = match crate::chat::sandbox::language_of(args).as_str() {
        "python" => (if cfg!(windows) { "python" } else { "python3" }, "-c", "-"),
        "javascript" => ("node", "-e", "-"),
        "bash" => ("bash", "-c", "-s"),
        other => {
            return Err(ChatError::Invalid(format!(
                "Unknown language `{other}`. Use python, javascript or bash."
            )))
        }
    };
    let seconds = args
        .get("timeout_seconds")
        .and_then(Value::as_u64)
        .unwrap_or(30);
    let timeout = seconds.saturating_mul(1000).clamp(1000, COMMAND_MS);
    // Windows' `cmd` has no here-document (and no sandbox, so every command asks there): the
    // program goes as an argument.
    if cfg!(windows) {
        return Ok(serde_json::json!({
            "command": format!("{program} {flag} …"),
            "script": { "program": program, "args": [flag, code] },
            "timeout": timeout,
        }));
    }
    // A delimiter the program cannot contain, so it cannot end the here-document early.
    let end = format!("CORTEX_{}", uuid::Uuid::new_v4().simple()).to_uppercase();
    let code = code.strip_suffix('\n').unwrap_or(code);
    Ok(serde_json::json!({
        "command": format!("{program} {stdin} <<'{end}'\n{code}\n{end}"),
        "timeout": timeout,
    }))
}
