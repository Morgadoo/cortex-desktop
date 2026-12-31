//! Bind the kernel's interactive Code policy to the session's admitted folder and local guard.
use super::{approval_risk, ApprovalMode, ChatTool, Host, SessionScope, Value};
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
pub(super) fn resolved(path: &Path) -> Option<PathBuf> {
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
    let root = crate::chat::scope::shell_folder(scope)?.to_path_buf();
    let scratch = scratch(dir, chat);
    let roots = [root];
    let at = |path: &Path| locate(&roots, scratch.as_deref(), sandboxed, path);
    let on_main = || on_main(&roots[0]);
    code_auto::classify(tool, input, sandboxed, at, on_main, curl_is_direct)
}

/// Whether `curl` on this computer goes to the address it is given: no proxy in its environment
/// and no file of settings of its own.
pub(in crate::chat::turn) fn curl_is_direct() -> bool {
    const CHANGED_BY: [&str; 7] = [
        "http_proxy",
        "https_proxy",
        "HTTPS_PROXY",
        "all_proxy",
        "ALL_PROXY",
        "CURL_HOME",
        "XDG_CONFIG_HOME",
    ];
    let set = |name: &&str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    let settings = |home: PathBuf| {
        [".curlrc", ".config/curlrc", ".config/.curlrc"]
            .iter()
            .any(|file| home.join(file).symlink_metadata().is_ok())
    };
    !CHANGED_BY.iter().any(set) && dirs::home_dir().is_some_and(|home| !settings(home))
}

/// The conversation's private scratch folder, when it is where the app keeps it.
pub(super) fn scratch(dir: &Path, chat: &str) -> Option<PathBuf> {
    crate::chat::sandbox::workspace(dir, chat)
        .ok()
        .and_then(|p| resolved(&p))
        .filter(|p| resolved(dir).is_some_and(|d| *p == d.join("chat").join("sandbox").join(chat)))
}

/// Whether `root` is on its main branch, or on none git can name.
pub(super) fn on_main(root: &Path) -> bool {
    crate::chat::code::git(root, &["branch", "--show-current"])
        .is_none_or(|s| matches!(s.trim(), "main" | "master" | ""))
}

/// Where `path` is among the folders a call may reach, the first being where it starts.
pub(super) fn locate(
    roots: &[PathBuf],
    scratch: Option<&Path>,
    sandboxed: bool,
    path: &Path,
) -> Location {
    // These are private tmpfs mounts only when execution is pinned to the sandbox.
    if sandboxed && !path.components().any(|c| c == Component::ParentDir) {
        for tmp in [Path::new("/tmp"), Path::new("/var/tmp")] {
            if path == tmp {
                return Location::Root;
            }
            if path.starts_with(tmp) && !roots.iter().any(|root| path.starts_with(root)) {
                return Location::Inside;
            }
        }
    }
    let Some(full) = roots.first().and_then(|root| resolved(&root.join(path))) else {
        return Location::Outside;
    };
    if code_auto::secret(&full.to_string_lossy()) {
        return Location::Secret;
    }
    for base in roots.iter().map(PathBuf::as_path).chain(scratch) {
        if full == base {
            return Location::Root;
        }
        if full.starts_with(base) {
            return Location::Inside;
        }
    }
    Location::Outside
}

/// Whether `path` is `folder` or in it, with links followed.
pub(in crate::chat::turn) fn is_in(folder: &Path, path: &Path) -> bool {
    let folder = resolved(folder);
    folder.is_some_and(|folder| resolved(path).is_some_and(|path| path.starts_with(folder)))
}

/// The most names a pattern may stand for in a command that runs without a card.
const MOST_NAMES: usize = 5_000;

/// Whether a command that only reads by its words opens nothing outside `roots`, with every link
/// followed. Asked for the decision, and again after a card: what a program changes in the moment
/// before the command starts is not seen.
pub(super) fn reads_inside(
    roots: &[PathBuf],
    scratch: Option<&Path>,
    command: &str,
    workdir: &str,
) -> bool {
    let Some(first) = roots.first() else {
        return false;
    };
    let Some(named) = cortex_kernel::read_only::named_here(command, &first.join(workdir)) else {
        return false;
    };
    let inside = |path: &Path| {
        let place = locate(roots, scratch, false, path);
        matches!(place, Location::Root | Location::Inside)
    };
    named.iter().all(|name| {
        let itself = name.from.join(&name.path);
        let matched = match name.pattern {
            true => expanded(&name.from, &name.path),
            false => Some(Vec::new()),
        };
        // A file whose name starts with a dash would be read as an option.
        let option = |path: &Path| {
            let own = path.strip_prefix(&name.from).unwrap_or(path);
            own.to_string_lossy().starts_with('-')
        };
        matched.is_some_and(|paths| {
            !paths.iter().any(|path| option(path))
                && paths.iter().chain([&itself]).all(|path| {
                    inside(path)
                        && (!name.opens_folder
                            || !path.is_dir()
                            || std::fs::read_dir(path).is_ok_and(|entries| {
                                entries.flatten().all(|entry| inside(&entry.path()))
                            }))
                })
        })
    })
}

/// What the shell may put in place of `pattern` in `from`, or more; `None` for too much of it.
fn expanded(from: &Path, pattern: &str) -> Option<Vec<PathBuf>> {
    let part = |part: &str| match part {
        // Which brackets were quoted is not known here.
        part if part.contains(['[', ']', '\\']) || part.contains("**") => "*".to_string(),
        part => part.to_string(),
    };
    let parts: Vec<String> = pattern.split('/').map(part).collect();
    let folder = glob::Pattern::escape(from.to_str()?);
    let found = glob::glob(&format!("{folder}/{}", parts.join("/"))).ok()?;
    let paths: Vec<PathBuf> = (found.take(MOST_NAMES + 1))
        .collect::<Result<_, _>>()
        .ok()?;
    (paths.len() <= MOST_NAMES).then_some(paths)
}

pub(in crate::chat::turn) type Notes = std::sync::Mutex<Vec<String>>;

/// The local Decisor's word on a command whose effect the reader cannot place: a level when it is
/// sure the command is hard to undo, which adds a card, or a line in the timeline that says it
/// went ahead. The arguments never go to a remote model.
pub(in crate::chat::turn) async fn review(
    notes: &Notes,
    host: &dyn Host,
    guard: Arc<Decisor>,
    chat: &str,
    tool: &ChatTool,
    input: &Value,
) -> Option<RiskLevel> {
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
    // Keep tool arguments and model prose out of persisted notices. These fixed reasons
    // use the same translations as approval cards.
    let reason = match answer {
        Some(a) if a.confident && a.choice >= RiskLevel::HardToUndo => return Some(a.choice),
        Some(a) if a.confident && a.choice == RiskLevel::Beyond => {
            "this goes beyond what you asked"
        }
        _ => "No explicit risk detected",
    };
    let text = format!("Allowed automatically: {reason}");
    notes
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(text.clone());
    host.emit(ChatEvent::Notice {
        conversation_id: chat.into(),
        text,
    });
    None
}
