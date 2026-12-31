//! The version of a file that does not stay in its place, when two devices changed it: a chat
//! becomes a chat of its own, and any other file goes to `chat/sync-kept`, under its own path.
//! The list of when each artifact was opened is joined instead: it changes on every device.

use std::collections::BTreeMap;
use std::path::Path;

use cortex_artifacts::Timestamp;
use serde_json::Value;

use super::{named, sha256, Place, StoreError};

/// Never synced, cleared or read by the app; "Export all data" takes it along.
const FOLDER: &str = "chat/sync-kept";
const CHATS: &str = "chat/conversations/";
const OPENED: &str = "chat/artifact-store/opened.json";

/// Both versions of `path` as one, for the file that can be joined without losing anything: the
/// last time that each artifact was opened.
pub(super) fn joined(path: &str, one: &[u8], other: &[u8]) -> Option<Vec<u8>> {
    if path != OPENED {
        return None;
    }
    let read = |bytes| serde_json::from_slice::<BTreeMap<String, Timestamp>>(bytes).ok();
    let mut times = read(one)?;
    for (id, at) in read(other)? {
        let last = times.entry(id).or_insert_with(|| at.clone());
        if at.as_str() > last.as_str() {
            *last = at;
        }
    }
    serde_json::to_vec(&times).ok()
}

/// Keeps `bytes`, the version of `path` that `stays` is chosen over, and says under which name the
/// person finds it. The same version is kept once.
pub(super) fn keep(
    config_dir: &Path,
    place: &Place,
    path: &str,
    bytes: &[u8],
    stays: &[u8],
) -> Result<String, StoreError> {
    let (rel, name, bytes) = second_chat(path, bytes, stays).unwrap_or_else(|| {
        let folder = &sha256(bytes)[..12];
        let rel = named(&Path::new(FOLDER).join(folder).join(path));
        (rel.clone(), rel, bytes.to_vec())
    });
    let target = config_dir.join(&rel);
    if place
        .folder()
        .hold(Path::new(&rel))
        .is_ok_and(|held| held.is_file())
    {
        return Ok(name);
    }
    crate::chat::at_rest::with_stored_bytes(&target, &bytes, |stored| {
        place.check(&rel, None)?;
        place.replace(&rel, stored)
    })
    .map_err(|e| StoreError::write(&target, e))?;
    Ok(name)
}

/// The chat in `bytes` as another one: its path, title and contents. Its id comes from what it
/// holds, so that two devices that keep it make the same chat. `None` where it says nothing that
/// the one that `stays` does not: another title or a pin is no second chat to read.
fn second_chat(path: &str, bytes: &[u8], stays: &[u8]) -> Option<(String, String, Vec<u8>)> {
    if !path.starts_with(CHATS) {
        return None;
    }
    let mut chat: Value = serde_json::from_slice(bytes).ok()?;
    let same = serde_json::from_slice::<Value>(stays).is_ok_and(|other| {
        let said = ["messages", "branches", "versions"];
        said.iter().all(|part| chat.get(part) == other.get(part))
    });
    if same {
        return None;
    }
    let fields = chat.as_object_mut()?;
    let digest = sha256(&[path.as_bytes(), bytes].concat());
    let id = uuid::Uuid::parse_str(&digest[..32]).ok()?.to_string();
    let title = fields
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let title = format!("{title} (2)").trim().to_string();
    fields.insert("id".into(), id.clone().into());
    fields.insert("title".into(), title.clone().into());
    let bytes = serde_json::to_vec_pretty(&chat).ok()?;
    Some((format!("{CHATS}{id}.json"), title, bytes))
}
