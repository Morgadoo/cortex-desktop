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
        .and_then(|p| resolved(&p));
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
