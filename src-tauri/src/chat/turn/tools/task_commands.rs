//! "Always allow" for a chat's tool, and a folder's isolated commands under one approval (change
//! `code-run-in-worktree`, design D3).
//!
//! The `run` of a code task, or of a chat in a Code folder, that runs isolated (a container or
//! bubblewrap: only the folder writable, no home folder, no network) asks once per chat. The yes
//! is kept as a grant of the chat in `chat/grants.json` under [`GRANT`], recorded in the activity
//! log (R6.11) and revoked in Settings → Privacy like any other. What isolation does not cover
//! asks by itself (`cortex_kernel::approval::decide`): a command on this computer has a grant of
//! its own (`grants::WITHOUT_ISOLATION`).

use cortex_kernel::approval::decide::Place;
use cortex_kernel::tool::ChatTool;
use serde_json::Value;

use super::facts::is_native_code;
use crate::chat::error::ChatError;
use crate::chat::grants::WITHOUT_ISOLATION;
use crate::tools::connectors::bash::{ISOLATED_ONLY, ON_COMPUTER, SCRIPT};
use crate::tools::session_scope::SessionScope;

/// The grant's tool name: a folder's isolated commands, as one permission.
pub(in crate::chat::turn) const GRANT: &str = "task_commands";

/// The same for isolated commands that may use the network, which the first does not cover.
pub(super) const NETWORK_GRANT: &str = "network_commands";

/// "Always allow" on the card of an agent that asks first, for isolated commands. It answers the
/// chat's approval mode too; [`GRANT`] answers only that, and says nothing of the agent's own rule.
pub(super) const AGENT_GRANT: &str = "agent_task_commands";

/// Whether `tool` runs a command line: the Shell's, or one left running.
pub(super) fn is_command(tool: &ChatTool) -> bool {
    matches!(tool.connector_id.as_deref(), Some("bash" | "terminal"))
}

/// What "Always allow" is kept under: the tool, or, for a command of a folder, where it runs. So a
/// yes to isolated commands never covers one on this computer, whatever becomes of the folder.
pub(super) fn grant_key<'a>(tool: &'a ChatTool, scope: &SessionScope, place: Place) -> &'a str {
    match place {
        _ if !is_command(tool) => &tool.name,
        Place::Isolated => GRANT,
        Place::IsolatedOnline => NETWORK_GRANT,
        _ if crate::chat::scope::shell_folder(scope).is_some() => WITHOUT_ISOLATION,
        _ => &tool.name,
    }
}

/// What "Always allow" on the card of an agent that asks first is kept under. A yes to its tool
/// says nothing of where a command may run, so on this computer it is the tool's alone. One to
/// isolated code is for that isolation, and covers no code on this computer.
pub(super) fn agent_key(tool: &ChatTool, place: Place) -> String {
    match place {
        Place::Isolated if is_command(tool) => AGENT_GRANT.into(),
        Place::IsolatedOnline if is_command(tool) => NETWORK_GRANT.into(),
        Place::Isolated if is_native_code(tool) => format!("isolated_code:{}", tool.name),
        Place::IsolatedOnline if is_native_code(tool) => format!("online_code:{}", tool.name),
        _ => tool.name.clone(),
    }
}

/// Whether `tool` is the Shell's command.
pub(super) fn is_shell(tool: &ChatTool) -> bool {
    tool.connector_id.as_deref() == Some("bash") && tool.tool_name == "run"
}

/// Whether `input` is a Shell command that only reads (change `dogfood-fixes-1`), which never
/// asks: anywhere in a code task's sandbox (no home folder, no network), and on this computer
/// when it names nothing outside its folder. One that asks for this computer is not such a
/// command: reading needs nothing that isolation leaves out.
pub(super) fn reads_only(tool: &ChatTool, input: &Value, sandboxed: bool) -> bool {
    let command = input.get("command").and_then(Value::as_str);
    // A program given by the app is not the command line.
    let Some(command) = command.filter(|_| is_shell(tool) && input.get(SCRIPT).is_none()) else {
        return false;
    };
    if sandboxed {
        return cortex_kernel::read_only::reads_only(command);
    }
    input.get(ON_COMPUTER) != Some(&Value::Bool(true))
        && cortex_kernel::read_only::reads_only_here(command)
}

/// Whether `scope` is a code task's: its worktree is the root commands run in.
pub(in crate::chat::turn) fn in_task(scope: &SessionScope) -> bool {
    scope
        .roots
        .iter()
        .any(|r| r.shell && r.origin == crate::tools::session_scope::RootOrigin::Worktree)
}

/// Whether `run_code` runs in the chat's own folder, as the Shell command it becomes there, and not
/// in the workspace: in tasks and interactive Code Auto.
pub(in crate::chat::turn) fn code_runs_in_folder(
    mode: super::ApprovalMode,
    scope: &SessionScope,
    config_dir: &std::path::Path,
) -> bool {
    in_task(scope) || super::code_auto::enabled(mode, scope, config_dir)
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

/// Marks a command decided as isolated, and a task's `run` with the Shell off, so the connector
/// runs it isolated or not at all; any other call is left as it is.
pub(super) fn isolated_only(
    isolated: bool,
    registry: &crate::tools::registry::ToolRegistry,
    tool: &ChatTool,
    scope: &SessionScope,
    mut input: Value,
) -> Value {
    let only = isolated || shell_off_in_task(registry, tool, scope);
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
    // Windows cmd has no here-document; the program goes as an argument. The card shows it too.
    if cfg!(windows) {
        return Ok(serde_json::json!({
            "command": format!("{program} {flag}\n{code}"),
            (SCRIPT): { "program": program, "args": [flag, code] },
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
