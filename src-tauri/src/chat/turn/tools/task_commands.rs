//! "Always allow" for a chat's tool, and a code task's commands under one approval (change
//! `code-run-in-worktree`, design D3).
//!
//! A code task's `run` that runs in its sandbox (a container or bubblewrap: only the worktree
//! writable, no home folder, no network) asks once per task. The yes is kept as a grant of the
//! task's chat in `chat/grants.json` under [`GRANT`], recorded in the activity log (R6.11) and
//! revoked in Settings → Privacy like any other. What the sandbox does not cover asks by itself
//! (`cortex_kernel::approval::decide`).

use cortex_kernel::approval::decide::Place;
use cortex_kernel::tool::ChatTool;
use serde_json::Value;

use crate::chat::error::ChatError;
use crate::tools::connectors::bash::ISOLATED_ONLY;
use crate::tools::session_scope::SessionScope;

/// The grant's tool name: a code task's sandboxed commands, as one permission.
pub(in crate::chat::turn) const GRANT: &str = "task_commands";

/// The same for isolated commands that may use the network, which the first does not cover.
pub(super) const NETWORK_GRANT: &str = "network_commands";

/// "Always allow" on the card of an agent that asks first, for isolated commands. It answers the
/// chat's approval mode too; [`GRANT`] answers only that, and says nothing of the agent's own rule.
pub(super) const AGENT_GRANT: &str = "agent_task_commands";

/// What "Always allow" is kept under: the tool, or, for a command that runs isolated, that alone.
/// So a yes to isolated commands never covers one on this computer.
pub(super) fn grant_key(tool: &ChatTool, place: Place) -> &str {
    match (tool.connector_id.as_deref(), place) {
        (Some("bash" | "terminal"), Place::Isolated) => AGENT_GRANT,
        (Some("bash" | "terminal"), Place::IsolatedOnline) => NETWORK_GRANT,
        _ => &tool.name,
    }
}

/// Whether `tool` is the Shell's command.
pub(super) fn is_shell(tool: &ChatTool) -> bool {
    tool.connector_id.as_deref() == Some("bash") && tool.tool_name == "run"
}

/// Whether `input` is a Shell command that only reads (change `dogfood-fixes-1`), which never
/// asks: anywhere in a code task's sandbox (no home folder, no network), and on this computer
/// when it names nothing outside its folder.
pub(super) fn reads_only(tool: &ChatTool, input: &Value, sandboxed: bool) -> bool {
    let command = input.get("command").and_then(Value::as_str);
    // A program given by the app is not the command line.
    let Some(command) = command.filter(|_| is_shell(tool) && input.get("script").is_none()) else {
        return false;
    };
    if sandboxed {
        cortex_kernel::read_only::reads_only(command)
    } else {
        cortex_kernel::read_only::reads_only_here(command)
    }
}

/// Whether `scope` is a code task's: its worktree is the root commands run in.
pub(in crate::chat::turn) fn in_task(scope: &SessionScope) -> bool {
    scope
        .roots
        .iter()
        .any(|r| r.shell && r.origin == crate::tools::session_scope::RootOrigin::Worktree)
}

/// Whether `tool` is a code task's `run` while the user switched the Shell off: it is offered
/// only because it runs in the task's sandbox (change `sandboxed-background`, D4), so it runs
/// there or not at all, never on this computer.
fn shell_off_in_task(
    registry: &crate::tools::registry::ToolRegistry,
    tool: &ChatTool,
    scope: &SessionScope,
) -> bool {
    is_shell(tool) && in_task(scope) && !registry.is_connector_enabled("bash")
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
    // Windows cmd has no here-document; the program goes as an argument.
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
