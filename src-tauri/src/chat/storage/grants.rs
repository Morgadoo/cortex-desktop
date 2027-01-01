//! "Always allow" in a chat: the tools the person let run without asking in one conversation,
//! kept until revoked (`chat/grants.json`), listed in Settings → Privacy, and recorded in the
//! activity log when granted and revoked (R6.11).
//!
//! A grant answers the card that asked; it never silences what asks in every mode (destructive
//! calls, the app's own data, sending and paying): the callers check those first.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::chat::audit::{Entry, Kind, Outcome};
use crate::support::error::StoreError;
use crate::tools::allowed_folder::AllowedFolder;

/// The grant to edit and run commands without isolation in the folders where the person allowed
/// commands. Taking it back stops what the chat left running under it
/// ([`Terminals::revoke_grant`](crate::chat::terminal::Terminals::revoke_grant)).
pub(crate) const WITHOUT_ISOLATION: &str = "without_isolation";

/// The grant to change files in a folder that the person added to the chat ([`Grant::folder`]).
pub(crate) const CHANGE_FOLDER: &str = "change_folder";

/// The grant to act on a website. No tool is named like this or the other two: a connector's tool
/// has `__` in its name and never a colon.
pub(crate) use cortex_tools::exposure::outside::site_key as site;

/// The websites `conversation` may act on.
pub(crate) fn sites(config_dir: &Path, conversation: &str) -> Vec<String> {
    let grants = list(config_dir).into_iter();
    grants
        .filter(|g| g.conversation == conversation)
        .filter_map(|g| g.tool.strip_prefix("site:").map(str::to_string))
        .collect()
}

/// The grant to act on websites from the machine of the agent `id`.
pub(crate) fn machine(id: &str) -> String {
    format!("machine:{id}")
}

/// The grant to set the agent `id` to work with a message.
pub(crate) fn handover(id: &str) -> String {
    format!("{}:{id}", crate::chat::tool_names::MESSAGE_AGENT)
}

/// One grant.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Grant {
    pub id: String,
    pub conversation: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub at: DateTime<Utc>,
    /// Given with "Continue" on a card of Automatic, which says what it lets the chat do there. The
    /// modes that ask about each command wait for "Always allow".
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automatic: bool,
    /// What the tool of a connected server ([`pin`](crate::tools::registry::ToolRegistry::pin)), or
    /// one that the assistant wrote, was when the person allowed it: the grant is for that alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<String>,
    /// The folder of [`CHANGE_FOLDER`], as it was when the person allowed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<AllowedFolder>,
}

fn path(config_dir: &Path) -> PathBuf {
    crate::chat::store::chat_dir(config_dir).join("grants.json")
}

/// Every grant, oldest first.
pub(crate) fn list(config_dir: &Path) -> Vec<Grant> {
    crate::chat::at_rest::read_to_string(path(config_dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save(config_dir: &Path, grants: &[Grant]) -> Result<(), StoreError> {
    let path = path(config_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| StoreError::write(parent, e))?;
    }
    let text = serde_json::to_string_pretty(grants).map_err(|source| StoreError::Encode {
        path: path.clone(),
        source,
    })?;
    crate::chat::at_rest::write(&path, text).map_err(|e| StoreError::write(&path, e))
}

/// Whether `tool` is always allowed in `conversation`.
pub(crate) fn allowed(config_dir: &Path, conversation: &str, tool: &str) -> bool {
    list(config_dir)
        .iter()
        .any(|g| g.conversation == conversation && g.tool == tool)
}

/// Lets `tool` run without asking in `conversation` until revoked, and records it.
pub(crate) fn grant(config_dir: &Path, conversation: &str, tool: &str, agent: Option<&str>) {
    grant_pinned(config_dir, conversation, tool, agent, None);
}

/// The same for the tool as it is now ([`Grant::pin`]).
pub(crate) fn grant_pinned(
    dir: &Path,
    conversation: &str,
    tool: &str,
    agent: Option<&str>,
    pin: Option<&str>,
) {
    keep(dir, conversation, tool, agent, pin, false);
}

/// The same with "Continue" on a card of Automatic ([`Grant::automatic`]).
pub(crate) fn grant_in_automatic(dir: &Path, conversation: &str, tool: &str, agent: Option<&str>) {
    keep(dir, conversation, tool, agent, None, true);
}

fn keep(
    config_dir: &Path,
    conversation: &str,
    tool: &str,
    agent: Option<&str>,
    pin: Option<&str>,
    automatic: bool,
) {
    let _one_writer = cortex_store::file_lock::hold(&path(config_dir));
    let mut grants = list(config_dir);
    // One for the tool as it was before says nothing of it as it is.
    grants.retain(|g| g.conversation != conversation || g.tool != tool || g.pin.as_deref() == pin);
    if let Some(held) = grants
        .iter_mut()
        .find(|g| g.conversation == conversation && g.tool == tool)
    {
        if automatic || !held.automatic {
            return;
        }
        // "Always allow" says more than the "Continue" it was given with before.
        held.automatic = false;
        if let Err(e) = save(config_dir, &grants) {
            log::warn!("could not keep an \"Always allow\": {e}");
        }
        return;
    }
    grants.push(Grant {
        id: uuid::Uuid::new_v4().to_string(),
        conversation: conversation.to_string(),
        tool: tool.to_string(),
        agent: agent.map(str::to_string),
        at: Utc::now(),
        automatic,
        pin: pin.map(str::to_string),
        folder: None,
    });
    if let Err(e) = save(config_dir, &grants) {
        log::warn!("could not keep an \"Always allow\": {e}");
        return;
    }
    crate::chat::audit::record(
        config_dir,
        Entry {
            agent: agent.map(str::to_string),
            ..Entry::new(Kind::Grant, Outcome::Granted, conversation, tool)
        },
    );
}

/// Lets `conversation` change files in `folder` until revoked, and records it.
pub(crate) fn allow_changes(
    config_dir: &Path,
    conversation: &str,
    folder: &AllowedFolder,
    agent: Option<&str>,
) -> Result<(), StoreError> {
    let _one_writer = cortex_store::file_lock::hold(&path(config_dir));
    let mut grants = list(config_dir);
    // One for the same place says what was there before.
    grants.retain(|g| !(g.conversation == conversation && g.is_for(&folder.path)));
    grants.push(Grant {
        id: uuid::Uuid::new_v4().to_string(),
        conversation: conversation.to_string(),
        tool: CHANGE_FOLDER.to_string(),
        agent: agent.map(str::to_string),
        at: Utc::now(),
        automatic: false,
        pin: None,
        folder: Some(folder.clone()),
    });
    save(config_dir, &grants)?;
    let entry = Entry {
        agent: agent.map(str::to_string),
        detail: folder.path.display().to_string(),
        ..Entry::new(Kind::Grant, Outcome::Granted, conversation, CHANGE_FOLDER)
    };
    crate::chat::audit::record(config_dir, entry);
    Ok(())
}

impl Grant {
    /// Whether this lets its chat change files in the folder at `path`.
    pub(crate) fn is_for(&self, path: &Path) -> bool {
        self.tool == CHANGE_FOLDER && self.folder.as_ref().is_some_and(|f| f.path == path)
    }
}

/// Takes grant `id` back and records it; the grants left.
pub(crate) fn revoke(config_dir: &Path, id: &str) -> Result<Vec<Grant>, StoreError> {
    let _one_writer = cortex_store::file_lock::hold(&path(config_dir));
    let mut grants = list(config_dir);
    let Some(i) = grants.iter().position(|g| g.id == id) else {
        return Ok(grants);
    };
    let gone = grants.remove(i);
    save(config_dir, &grants)?;
    crate::chat::audit::record(
        config_dir,
        Entry {
            agent: gone.agent.clone(),
            ..Entry::new(
                Kind::Revoke,
                Outcome::Revoked,
                &gone.conversation,
                &gone.tool,
            )
        },
    );
    Ok(grants)
}

/// Drops the grants whose conversation is gone for good (no revoke entry: nothing can use them).
pub(crate) fn forget_missing(config_dir: &Path, exists: impl Fn(&str) -> bool) -> Vec<Grant> {
    let _one_writer = cortex_store::file_lock::hold(&path(config_dir));
    let grants = list(config_dir);
    let kept: Vec<Grant> = grants
        .iter()
        .filter(|g| exists(&g.conversation))
        .cloned()
        .collect();
    if kept.len() != grants.len() {
        if let Err(e) = save(config_dir, &kept) {
            log::warn!("could not tidy the \"Always allow\" list: {e}");
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grants_are_kept_listed_and_revoked() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!allowed(dir.path(), "c1", "send_email"));
        grant(dir.path(), "c1", "send_email", Some("Mailer"));
        grant(dir.path(), "c1", "send_email", Some("Mailer"));
        // Kept on disk: a new read (as after a restart) still has it.
        assert!(allowed(dir.path(), "c1", "send_email"));
        assert!(!allowed(dir.path(), "c2", "send_email"), "one chat only");
        let listed = list(dir.path());
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].agent.as_deref(), Some("Mailer"));

        assert!(revoke(dir.path(), &listed[0].id).unwrap().is_empty());
        assert!(!allowed(dir.path(), "c1", "send_email"));
        let kinds: Vec<Kind> = crate::chat::audit::entries(dir.path(), None)
            .iter()
            .map(|e| e.kind)
            .collect();
        assert_eq!(kinds, [Kind::Grant, Kind::Revoke]);

        grant(dir.path(), "gone", "x", None);
        assert!(forget_missing(dir.path(), |c| c != "gone").is_empty());
    }
}
