//! Bind the kernel's interactive Code policy to the session's admitted folder and local guard.
use super::{approval_risk, ApprovalMode, ChatTool, Host, Outcome, SessionScope, Value};
use crate::chat::events::ChatEvent;
use crate::chat::models::decisor::{self, Decisor, Tier};
use cortex_kernel::approval::{
    code_auto::{self, Decision, Location},
    RiskLevel,
};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

pub(in crate::chat::turn) fn enabled(mode: ApprovalMode, scope: &SessionScope, dir: &Path) -> bool {
    mode == ApprovalMode::Auto
        && crate::chat::scope::shell_folder(scope).is_some_and(Path::is_dir)
        && !crate::chat::code::load_settings(dir).ask_more_often
}

/// Resolve links before parent components, also for outputs that do not yet exist.
fn resolved(path: &Path) -> Option<PathBuf> {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                if !result.pop() {
                    return None;
                }
            }
            Component::CurDir => (),
            c => {
                result.push(c);
                match result.symlink_metadata() {
                    Ok(m) if m.is_symlink() => result = result.canonicalize().ok()?,
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return None,
                    _ => (),
                }
            }
        }
    }
    Some(result)
}

/// The conversation's private scratch directory sits under protected app data. Mask only
/// that exact prefix for the name check; the kernel still checks the original resolved paths.
pub(in crate::chat::turn) fn names_protected(
    dir: &Path,
    chat: &str,
    tool: &ChatTool,
    input: &Value,
) -> bool {
    let protected = super::protected_places(dir);
    let check = |value| cortex_kernel::approval::names_protected(tool, value, &protected);
    if !check(input) {
        return false;
    }
    let Ok(scratch) = crate::chat::sandbox::workspace(dir, chat) else {
        return true;
    };
    let Some(prefix) = scratch.to_str() else {
        return true;
    };
    if resolved(&scratch) != resolved(dir).map(|p| p.join("chat").join("sandbox").join(chat)) {
        return true;
    }
    let mut masked = input.clone();
    for key in ["command", "path", "workdir"] {
        if let Some(Value::String(text)) = masked.get_mut(key) {
            *text = text.replace(&format!("{prefix}{}", std::path::MAIN_SEPARATOR), "./");
        }
    }
    check(&masked)
}

pub(in crate::chat::turn) fn decision(
    scope: &SessionScope,
    dir: &Path,
    chat: &str,
    tool: &ChatTool,
    input: &Value,
    sandboxed: bool,
) -> Option<Decision> {
    let root = crate::chat::scope::shell_folder(scope)?
        .canonicalize()
        .ok()?;
    let scratch = crate::chat::sandbox::workspace(dir, chat)
        .ok()
        .and_then(|p| resolved(&p))
        .filter(|p| resolved(dir).is_some_and(|d| *p == d.join("chat").join("sandbox").join(chat)));
    let locate = |path: &Path| {
        // These are private tmpfs mounts only when execution is pinned to the sandbox.
        if sandboxed && !path.components().any(|c| c == Component::ParentDir) {
            for tmp in [Path::new("/tmp"), Path::new("/var/tmp")] {
                if path == tmp {
                    return Location::Root;
                }
                if path.starts_with(tmp) && !path.starts_with(&root) {
                    return Location::Inside;
                }
            }
        }
        let Some(full) = resolved(&root.join(path)) else {
            return Location::Outside;
        };
        if code_auto::secret(&full.to_string_lossy()) {
            return Location::Secret;
        }
        for base in std::iter::once(&root).chain(scratch.iter()) {
            if full == *base {
                return Location::Root;
            }
            if full.starts_with(base) {
                return Location::Inside;
            }
        }
        Location::Outside
    };
    code_auto::classify(tool, input, locate, || {
        crate::chat::code::git(&root, &["branch", "--show-current"])
            .is_none_or(|s| matches!(s.trim(), "main" | "master" | ""))
    })
}

/// Why a command that is not isolated asks each time in the chat's folder, in every mode: the rules
/// of Automatic (a push, a change outside the folder, credentials), which "Always allow" never
/// covers. `None` outside a Code folder.
pub(in crate::chat::turn) fn never_kept(
    scope: &SessionScope,
    dir: &Path,
    chat: &str,
    tool: &ChatTool,
    input: &Value,
) -> Option<&'static str> {
    match decision(scope, dir, chat, tool, input, false)? {
        Decision::Ask(why) => Some(why),
        Decision::Run | Decision::Review => None,
    }
}

pub(in crate::chat::turn) type Notes = std::sync::Mutex<Vec<String>>;

/// Do not promote uncertainty to a card or send tool arguments to a remote model.
pub(in crate::chat::turn) async fn review(
    notes: &Notes,
    host: &dyn Host,
    guard: Arc<Decisor>,
    chat: &str,
    tool: &ChatTool,
    input: &Value,
) -> Result<(), Outcome> {
    let state = decisor::risk::state(&tool.name, input);
    let task = tokio::spawn(async move { guard.ask::<RiskLevel>(&state).await });
    let abort = task.abort_handle();
    let answer = match tokio::time::timeout(approval_risk::DECISOR_WAIT, task).await {
        Ok(Ok(answer)) if answer.tier != Tier::None => Some(answer),
        Err(_) => {
            abort.abort();
            None
        }
        _ => None,
    };
    let block = answer
        .as_ref()
        .is_some_and(|a| a.confident && a.choice >= RiskLevel::HardToUndo);
    // Keep tool arguments and model prose out of persisted notices. These fixed reasons
    // use the same translations as approval cards.
    let reason = match answer {
        Some(a) if block && a.reason == "it deletes files" => "it deletes something",
        Some(_) if block => "it is hard to undo",
        Some(a) if a.confident && a.choice == RiskLevel::Beyond => {
            "this goes beyond what you asked"
        }
        _ => "No explicit risk detected",
    };
    let text = if block {
        format!("Blocked automatically: {reason}")
    } else {
        format!("Allowed automatically: {reason}")
    };
    notes
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(text.clone());
    host.emit(ChatEvent::Notice {
        conversation_id: chat.into(),
        text: text.clone(),
    });
    if block {
        Err(Outcome::err(text))
    } else {
        Ok(())
    }
}
