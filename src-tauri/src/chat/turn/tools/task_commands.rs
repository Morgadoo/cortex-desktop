//! "Always allow" for a chat's tool, and a folder's isolated commands under one approval (change
//! `code-run-in-worktree`, design D3).
//!
//! The `run` of a code task, or of a chat in a Code folder, that runs isolated (a container or
//! bubblewrap: only the folder writable, no home folder, no network) asks once per chat. The yes
//! is kept as a grant of the chat in `chat/grants.json` under [`GRANT`], recorded in the activity
//! log (R6.11) and revoked in Settings → Privacy like any other. What isolation does not cover
//! still asks: a command with the network on, one that runs on this computer (which has a grant
//! of its own, `grants::WITHOUT_ISOLATION`), and whatever asks in every mode (a recursive delete,
//! the app's own data).

use std::path::Path;

use cortex_kernel::tool::ChatTool;
use serde_json::Value;

use crate::chat::error::ChatError;
use crate::tools::connectors::bash::{self, Place, ISOLATED_ONLY, ON_COMPUTER, SCRIPT};
use crate::tools::registry::ApprovalDecision;
use crate::tools::session_scope::SessionScope;

/// The grant's tool name: a folder's isolated commands, as one permission.
pub(in crate::chat::turn) const GRANT: &str = "task_commands";

/// The same for isolated commands that may use the network, which the first does not cover.
const NETWORK_GRANT: &str = "network_commands";

/// "Always allow" on the card of an agent that asks first, for isolated commands. It answers the
/// chat's approval mode too; [`GRANT`] answers only that, and says nothing of the agent's own rule.
pub(in crate::chat::turn) const AGENT_GRANT: &str = "agent_task_commands";

/// What "Always allow" is kept under: the tool, or, for a command of a folder, where it runs. So a
/// yes to isolated commands never covers one on this computer, whatever becomes of the folder.
pub(in crate::chat::turn) fn grant_key<'a>(
    tool: &'a ChatTool,
    scope: &SessionScope,
    place: Option<Place>,
) -> &'a str {
    match place {
        Some(Place::Isolated) => GRANT,
        Some(Place::Online) => NETWORK_GRANT,
        Some(Place::Computer) if crate::chat::scope::shell_folder(scope).is_some() => {
            crate::chat::grants::WITHOUT_ISOLATION
        }
        _ => &tool.name,
    }
}

/// A yes on the card: "Always allow" is kept for this chat under `key` ([`grant_key`]) until
/// revoked, and recorded (R6.11). "Continue" keeps nothing, except for an isolated command, where
/// any yes covers the next ones.
pub(super) fn grant_here(dir: Option<&Path>, chat: &str, key: &str, said: ApprovalDecision) {
    let kept = match said {
        ApprovalDecision::Always => true,
        ApprovalDecision::Once => key == GRANT,
        ApprovalDecision::Deny => false,
    };
    if let Some(dir) = dir.filter(|_| kept) {
        crate::chat::grants::grant(dir, chat, key, None);
    }
}

/// Whether `tool` is the Shell connector's `run`.
pub(super) fn is_shell(tool: &ChatTool) -> bool {
    tool.connector_id.as_deref() == Some("bash") && tool.tool_name == "run"
}

/// Where the Shell connector's `run` will run with `input`; `None` for every other tool.
pub(in crate::chat::turn) async fn place(
    tool: &ChatTool,
    input: &Value,
    scope: &SessionScope,
    dir: Option<&Path>,
) -> Option<Place> {
    if !is_shell(tool) {
        return None;
    }
    let Some(dir) = dir.map(Path::to_path_buf) else {
        return Some(Place::Computer);
    };
    let (scope, input) = (scope.clone(), input.clone());
    let place = tokio::task::spawn_blocking(move || bash::place(&scope, &dir, &input)).await;
    Some(place.unwrap_or(Place::Computer))
}

/// Why a command that leaves, or never had, an isolation asks: in Automatic, and of the commands
/// of a folder in every mode. One that only reads needs no card.
pub(super) fn on_computer(
    mode: cortex_kernel::approval::ApprovalMode,
    place: Option<Place>,
    tool: &ChatTool,
    input: &Value,
    scope: &SessionScope,
) -> Option<&'static str> {
    let said = mode == cortex_kernel::approval::ApprovalMode::Auto
        || crate::chat::scope::shell_folder(scope).is_some();
    (place == Some(Place::Computer) && said && !reads_only(tool, input, false))
        .then_some(cortex_kernel::approval::OUTSIDE_SANDBOX)
}

/// Why the person will be asked for the command `input` before it runs on this computer, or
/// `None` when no card for that is due: it is isolated, only reads, or this chat may work there.
pub(in crate::chat::turn) async fn asks_for_computer(
    mode: cortex_kernel::approval::ApprovalMode,
    tool: &ChatTool,
    input: &Value,
    scope: &SessionScope,
    dir: &Path,
    chat: &str,
) -> Option<&'static str> {
    let place = place(tool, input, scope, Some(dir)).await;
    on_computer(mode, place, tool, input, scope)
        .filter(|_| !crate::chat::grants::allowed(dir, chat, grant_key(tool, scope, place)))
}

/// Whether `input` is a Shell command that only reads (change `dogfood-fixes-1`), which never
/// asks: anywhere in a code task's sandbox (no home folder, no network), and on this computer
/// when it names nothing outside its folder. One that asks for this computer is not such a
/// command: reading needs nothing that isolation leaves out.
pub(super) fn reads_only(tool: &ChatTool, input: &Value, sandboxed: bool) -> bool {
    let command = input.get("command").and_then(Value::as_str);
    let Some(command) = command.filter(|_| is_shell(tool) && input.get(SCRIPT).is_none()) else {
        return false;
    };
    if sandboxed {
        return cortex_kernel::read_only::reads_only(command);
    }
    input.get(ON_COMPUTER) != Some(&Value::Bool(true))
        && cortex_kernel::read_only::reads_only_here(command)
}

/// Whether a call that runs without a card can send nothing, which answers the untrusted-content
/// gate's question (hidden text still asks): a task's command, offline in its sandbox, and a
/// command that only reads. So is a code task's file call in Automatic (change
/// `dogfood-fixes-1`): the Filesystem tools reach only the task's worktree, and its commands run
/// offline in the sandbox.
pub(super) fn sends_nothing(
    task: bool,
    tool: &ChatTool,
    input: &Value,
    mode: cortex_kernel::approval::ApprovalMode,
    scope: &SessionScope,
) -> bool {
    task || reads_only(tool, input, task)
        || (mode == cortex_kernel::approval::ApprovalMode::Auto
            && tool.connector_id.as_deref() == Some("filesystem")
            && in_task(scope))
}

/// Whether a grant of `chat` answers a call's card: the one kept under `key` ([`grant_key`]), or,
/// for an isolated command, that of an agent that asks first or the wider yes to every command.
pub(super) fn granted(dir: Option<&Path>, chat: &str, key: &str, tool: &ChatTool) -> bool {
    let kept = |key: &str| dir.is_some_and(|d| crate::chat::grants::allowed(d, chat, key));
    kept(key) || (key == GRANT && (kept(AGENT_GRANT) || kept(&tool.name)))
}

/// Whether `scope` is a code task's: its worktree is the root commands run in.
pub(in crate::chat::turn) fn in_task(scope: &SessionScope) -> bool {
    scope
        .roots
        .iter()
        .any(|r| r.shell && r.origin == crate::tools::session_scope::RootOrigin::Worktree)
}

/// Why Automatic asks for a call in a code task, if it does (change `dogfood-fixes-1`). The
/// task's sandbox is the boundary: what stays in it runs on its own. See [`automatic_reason`].
pub(super) async fn automatic_asks(
    mode: cortex_kernel::approval::ApprovalMode,
    tool: &ChatTool,
    input: &Value,
    scope: &SessionScope,
    sandboxed: bool,
) -> Option<&'static str> {
    if mode != cortex_kernel::approval::ApprovalMode::Auto || !in_task(scope) {
        return None;
    }
    let available = tokio::task::spawn_blocking(crate::tools::connectors::bash::sandbox_available)
        .await
        .unwrap_or(false);
    automatic_reason(tool, input, sandboxed, available)
}

/// Commands that publish the task's work: they need the network the sandbox does not have, and
/// they are for the person to decide.
const PUBLISHES: &[&str] = &["git push", "gh pr", "glab mr"];

/// Why Automatic asks for a code task's call: a command that would run on this computer (no
/// sandbox here, or the network on), one that publishes the work (`git push`, a pull request),
/// and an edit where no sandbox can run at all (`available`), since nothing then holds what the
/// task's commands could do with it. Reading never asks ([`granted`] answers it). `sandboxed`:
/// the call is a command in the task's sandbox.
pub(super) fn automatic_reason(
    tool: &ChatTool,
    input: &Value,
    sandboxed: bool,
    available: bool,
) -> Option<&'static str> {
    use cortex_kernel::approval::{
        needs_approval, ApprovalMode, NO_SANDBOX, OUTSIDE_SANDBOX, PUBLISHES_WORK,
    };
    if !needs_approval(tool, input, ApprovalMode::Ask) {
        return None;
    }
    match (tool.connector_id.as_deref(), tool.tool_name.as_str()) {
        (Some("bash"), "run") => {
            let command = input
                .get("command")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let squeezed = command.split_whitespace().collect::<Vec<_>>().join(" ");
            if PUBLISHES.iter().any(|p| squeezed.contains(p)) {
                Some(PUBLISHES_WORK)
            } else {
                (!sandboxed).then_some(OUTSIDE_SANDBOX)
            }
        }
        (Some("filesystem"), _) => (!available).then_some(NO_SANDBOX),
        _ => None,
    }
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
    place: Option<Place>,
    registry: &crate::tools::registry::ToolRegistry,
    tool: &ChatTool,
    scope: &SessionScope,
    mut input: Value,
) -> Value {
    let only = matches!(place, Some(Place::Isolated | Place::Online))
        || shell_off_in_task(registry, tool, scope);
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
