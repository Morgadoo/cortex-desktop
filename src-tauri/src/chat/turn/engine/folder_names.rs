//! The names of what is in the chat's own folders, at the start of each turn (change
//! `goal-and-proof`). The person says "my lease" and the folder has it: without the names the
//! model asked for the file, or wrote without it.
//!
//! To the rules on what may be sent, the list is what a search in those folders returns.

use cortex_tools::exposure::Scope;

use super::*;
use crate::chat::prompt::{Part, Prompt, USEFUL};
use crate::tools::registry::{FolderNames, ToolRegistry};
use crate::tools::session_scope::{RootOrigin, SessionScope};

/// The section's name, by which the context view and the activity log know it.
pub(in crate::chat) const SECTION: &str = "folder names";
/// The connector the names come from, and its tool that returns the same.
const FILES: &str = "filesystem";
const SEARCH: &str = "fs_search";

/// The names, for a turn that has the file tools: another cannot open what they name.
pub(super) fn read(
    registry: &ToolRegistry,
    scope: &SessionScope,
    offered: &[ChatTool],
) -> Option<String> {
    let files = |tool: &ChatTool| tool.connector_id.as_deref() == Some(FILES);
    if !scope.has_own_roots() || !offered.iter().any(files) {
        return None;
    }
    let found = registry.folder_names(FILES, scope);
    (!found.is_empty()).then(|| text(&found))
}

/// Adds them after everything that is the same from one message to the next.
pub(super) fn add(prompt: &mut Prompt, names: Option<&str>) {
    if let Some(names) = names {
        prompt.push_of_message(SECTION, USEFUL, names);
    }
}

/// Whether a prompt made of `parts` has them.
pub(super) fn sent(parts: &[Part]) -> bool {
    parts.iter().any(|part| part.name == SECTION)
}

/// Counts them as read by `chat`: private content of the person's own, not from outside. A page
/// read after them then meets a chat that has something private to give away.
pub(super) fn note(registry: &ToolRegistry, chat: &str) {
    registry.record_exposure(FILES, SEARCH, Scope::of(None, Some(chat)), None);
}

pub(super) fn text(found: &[FolderNames]) -> String {
    let mut out = String::new();
    for folder in found {
        let path = one_line(&folder.folder.display().to_string());
        out.push_str("\n\n");
        out.push_str(&match folder.origin {
            RootOrigin::ChatFolder | RootOrigin::Worktree => format!("In the folder `{path}` now"),
            RootOrigin::AddedToChat => format!(
                "The user added the folder `{path}` to this chat: its files can be read. In it now"
            ),
            RootOrigin::TaskFolder => {
                format!("This routine watches the folder `{path}`. In it now")
            }
        });
        if folder.names.is_empty() && folder.left_out == 0 && !folder.more {
            out.push_str(": nothing.");
            continue;
        }
        let names: Vec<String> = folder
            .names
            .iter()
            .map(|name| format!("`{}`", one_line(name)))
            .collect();
        out.push_str(&format!(", by name: {}", names.join(", ")));
        if folder.left_out > 0 {
            out.push_str(&format!(" and {} more", folder.left_out));
        }
        out.push('.');
        if folder.more {
            out.push_str(" It holds more than this list.");
        }
    }
    if found.iter().any(|folder| !folder.names.is_empty()) {
        out.push_str(
            " A name may not say what a file holds: search the contents too before you count, add \
             up or say that something is missing.",
        );
    }
    out
}

/// A name as one line that ends where its marks do: anyone can have named a file.
fn one_line(name: &str) -> String {
    cortex_tools::hidden_text::strip(name)
        .chars()
        .map(|c| match c {
            '`' | '\u{2028}' | '\u{2029}' => '\u{FFFD}',
            c if c.is_control() => '\u{FFFD}',
            c => c,
        })
        .collect()
}
