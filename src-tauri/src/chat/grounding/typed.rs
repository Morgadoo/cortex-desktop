//! The last messages typed in the message box, offered again there, and the chats each was sent in:
//! it leaves with the last of them. Not beside the lists of `chat/`, whose daily copies would keep it.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use chrono::{DateTime, Utc};
use cortex_store::file_lock::one_at_a_time;
use serde::{Deserialize, Serialize};

use super::references::saved_from_stays;
use crate::chat::error::ChatError;
use crate::chat::{at_rest, store};
use crate::support::settings_file::SettingsFile;

const FILE: SettingsFile<Vec<Typed>> = SettingsFile::sealed("chat/message-box/history.json");
const MOST: usize = 300;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Typed {
    text: String,
    /// None for one from before this was recorded, when no chat there was has it.
    #[serde(default)]
    chats: BTreeSet<String>,
    at: DateTime<Utc>,
}

fn change(dir: &Path, edit: impl FnOnce(&mut Vec<Typed>)) -> Result<Vec<Typed>, ChatError> {
    let changed = one_at_a_time(&FILE.path(dir), || {
        // One that cannot be read is not written over.
        let before = FILE.try_load(dir)?;
        let mut list = before.clone();
        edit(&mut list);
        list.truncate(MOST);
        if list != before {
            FILE.save(dir, &list)?;
        }
        Ok(list)
    });
    changed.map_err(ChatError::internal)?
}

/// Puts `text` first, once, with the chats it was sent in before.
fn put_first(list: &mut Vec<Typed>, text: String, mut chats: BTreeSet<String>) {
    if let Some(i) = list.iter().position(|t| t.text == text) {
        chats.extend(list.remove(i).chats);
    }
    let at = Utc::now();
    list.insert(0, Typed { text, chats, at });
}

/// Keeps what was `sent`, each text with its chat, but for temporary chats and those that stay on
/// this computer.
pub(crate) fn add(dir: &Path, sent: Vec<(String, String)>) -> Result<(), ChatError> {
    let mut kept = Vec::new();
    // What a chat refers to cannot be read then, and would count as confidential.
    let locked = at_rest::lock_reason(dir).is_some();
    for (text, id) in sent {
        let none = match store::find_conversation(dir, &id) {
            // One not saved yet is looked at each time by [`offered`].
            Ok(chat) => chat.is_some_and(|c| c.temporary || c.confidential),
            // The window holds it until the data is open.
            Err(e) if e.is_locked() => return Err(e.into()),
            Err(_) => true,
        };
        if !none && (locked || saved_from_stays(dir, &id) != Some(true)) {
            kept.push((text, BTreeSet::from([id])));
        }
    }
    let put = |list: &mut Vec<Typed>| kept.into_iter().for_each(|(t, c)| put_first(list, t, c));
    change(dir, put).map(drop)
}

/// Takes over what an earlier Cortex kept in the window, newest first. Once this returns, it is on
/// the disk and was read back, so the window may remove its copy.
pub(crate) fn take_over(dir: &Path, old: Vec<String>) -> Result<(), ChatError> {
    if old.is_empty() {
        return Ok(());
    }
    let of_no_chat = |text| (text, BTreeSet::new());
    let mut found: Vec<_> = old.into_iter().take(MOST).map(of_no_chat).collect();
    for folder in ["conversations", "trash"] {
        let files = std::fs::read_dir(store::chat_dir(dir).join(folder));
        for path in files.into_iter().flatten().flatten().map(|f| f.path()) {
            let id = path.file_stem().and_then(|s| s.to_str());
            let (Some(id), Ok(chat)) = (id, at_rest::read_to_string(&path)) else {
                continue;
            };
            // As the text is inside a saved chat, without the quotes around it.
            let has = |f: &&mut (String, _)| {
                let quoted = serde_json::Value::from(f.0.as_str()).to_string();
                chat.contains(&quoted[1..quoted.len() - 1])
            };
            for f in found.iter_mut().filter(has) {
                f.1.insert(id.into());
            }
        }
    }
    let list = change(dir, |list| {
        for (text, chats) in found.into_iter().rev() {
            put_first(list, text, chats);
        }
    })?;
    let f = std::fs::File::options().write(true).open(FILE.path(dir));
    f.and_then(|f| f.sync_all()).map_err(ChatError::internal)?;
    let same = (FILE.try_load(dir)? == list).then_some(());
    same.ok_or_else(|| ChatError::Invalid("The history changed meanwhile.".into()))
}

/// What the message box offers, newest first. What was sent only in chats that stay on this computer
/// is not offered in others.
pub(crate) fn offered(dir: &Path) -> Result<Vec<String>, ChatError> {
    let mut seen = HashMap::new();
    let mut stays = |id: &String| {
        let now = || saved_from_stays(dir, id) == Some(true);
        *seen.entry(id.clone()).or_insert_with(now)
    };
    let mut list = FILE.try_load(dir)?;
    list.retain(|t| t.chats.is_empty() || !t.chats.iter().all(&mut stays));
    Ok(list.into_iter().map(|t| t.text).collect())
}

/// Forgets what was sent only in chats that are gone, also from the bin. A chat that is not one of
/// the `deleted` may not be saved yet, so its messages wait a day.
pub(crate) fn forget(dir: &Path, deleted: &[String]) -> Result<(), ChatError> {
    let chats = store::chat_dir(dir);
    // Without the folder of the chats nothing says that one is gone.
    if !FILE.path(dir).exists() || !chats.join("conversations").is_dir() {
        return Ok(());
    }
    let recent = Utc::now() - chrono::Duration::days(1);
    let gone = |id: &String| {
        let binned = chats.join("trash").join(format!("{id}.json"));
        store::is_gone(dir, id) && matches!(binned.try_exists(), Ok(false))
    };
    let stays = |t: &mut Typed| {
        let (at, old) = (t.at, t.chats.is_empty());
        t.chats
            .retain(|id| !gone(id) || (at > recent && !deleted.contains(id)));
        old || !t.chats.is_empty()
    };
    change(dir, |list| list.retain_mut(stays)).map(drop)
}

/// Forgets all of it, also when it is damaged.
pub(crate) fn clear(dir: &Path) -> Result<(), ChatError> {
    let cleared = one_at_a_time(&FILE.path(dir), || FILE.save(dir, &Vec::<Typed>::new()));
    Ok(cleared.map_err(ChatError::internal)??)
}

#[cfg(test)]
mod tests;
