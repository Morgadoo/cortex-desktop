//! The version of a file that does not stay in its place, when two devices changed it: a chat
//! becomes a chat of its own, and any other file goes to `chat/sync-kept`, under its own path.
//! The lists of when each artifact was opened and of which one keeps the versions of what are
//! joined instead: they change on every device.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::Path;

use cortex_artifacts::Timestamp;
use cortex_store::references::References;
use serde_json::{Map, Value};

use super::{named, sha256, Place, StoreError};

/// Never synced, cleared or read by the app; "Export all data" takes it along.
pub(super) const FOLDER: &str = "chat/sync-kept";
/// In it, what came from an artifact, encrypted as artifacts are (`at_rest::ALWAYS_SEALED`).
const OF_ARTIFACTS: &str = "chat/sync-kept/artifacts";
const CHATS: &str = "chat/conversations/";
/// What a chat says and what a person sets on it, but for its title. The rest follows from them.
const OF_THE_PERSON: &[&str] = &[
    "messages",
    "branches",
    "versions",
    "ratings",
    "ratingReasons",
    "cutThoughts",
    "bookmarks",
    "widgets",
    "tags",
    "folders",
    "params",
    "projectId",
    "shareWithProject",
    "pinned",
    "archived",
    "confidential",
];
const OPENED: &str = "chat/artifact-store/opened.json";
const INDEX: &str = "chat/artifact-store/items.json";

/// Both versions of `path` as one, for the files that can be joined: the last time that each
/// artifact was opened, and which artifact has the versions of each agent, page and so on. Where
/// both name one for the same thing, the one that is `there` stays.
pub(super) fn joined(path: &str, ours: &[u8], there: &[u8]) -> Option<Vec<u8>> {
    if path == INDEX {
        return cortex_store::artifacts::joined_index(there, ours);
    }
    if path != OPENED {
        return None;
    }
    let read = |bytes| serde_json::from_slice::<BTreeMap<String, Timestamp>>(bytes).ok();
    let mut times = read(ours)?;
    for (id, at) in read(there)? {
        let last = times.entry(id).or_insert_with(|| at.clone());
        if at.as_str() > last.as_str() {
            *last = at;
        }
    }
    serde_json::to_vec(&times).ok()
}

/// Whether `path` is a list of confidential memories or pages, or of confidential chats that were
/// deleted. Two versions of one are always joined: what only one of them has would be open again on the
/// devices that have it in the open list, or that do not have the chat.
pub(super) fn stays_here(path: &str) -> bool {
    let name = path.strip_prefix("chat/canvases/confidential-");
    matches!(
        name,
        Some("memories.json" | "knowledge.json" | "chats.json")
    )
}

/// The shared list `there` with the records that only `ours` has, by their id, for a device that
/// never synced this list: what is there stays. Also whether something else differs, a record that
/// is in both or what is around the list, so that ours is to be set aside. `None` for what is not a
/// list of records.
pub(super) fn with_ours(path: &str, there: &[u8], ours: &[u8]) -> Option<(Vec<u8>, bool)> {
    let part = match path {
        "chat/projects.json" | "chat/agents.json" | "chat/knowledge.json" => None,
        _ if stays_here(path) => None,
        "chat/memories.json" => Some("items"),
        _ => return None,
    };
    fn list<'a>(all: &'a mut Value, part: Option<&str>) -> Option<&'a mut Vec<Value>> {
        match part {
            Some(part) => all.get_mut(part)?.as_array_mut(),
            None => all.as_array_mut(),
        }
    }
    let id = |record: &Value| Some(record.get("id")?.as_str()?.to_string());
    let mut all: Value = serde_json::from_slice(there).ok()?;
    let mut ours: Value = serde_json::from_slice(ours).ok()?;
    let records = list(&mut all, part)?;
    let mut known = BTreeMap::new();
    for record in records.iter() {
        known.insert(id(record)?, record.clone());
    }
    let before = records.len();
    let mine = std::mem::take(list(&mut ours, part)?);
    let theirs = std::mem::take(records);
    let mut differs = all != ours;
    let records = list(&mut all, part)?;
    *records = theirs;
    for record in mine {
        match known.get(&id(&record)?) {
            Some(same) => differs |= *same != record,
            None => records.push(record),
        }
    }
    let bytes = match records.len() == before {
        true => there.to_vec(),
        false => serde_json::to_vec_pretty(&all).ok()?,
    };
    Some((bytes, differs))
}

/// Which of two versions of the chat at `path` has all that the other one says, when it only went
/// on from there: `Greater` for `one`. Nothing is set aside then. A chat whose person changed
/// something else about it, as its tags, did more than go on.
pub(super) fn went_on(path: &str, one: &[u8], other: &[u8]) -> Option<Ordering> {
    if !path.starts_with(CHATS) {
        return None;
    }
    let read = |bytes| serde_json::from_slice::<Map<String, Value>>(bytes).ok();
    let (one, other) = (read(one)?, read(other)?);
    let said = |chat: &Map<String, Value>| Some(chat.get("messages")?.as_array()?.len());
    let order = said(&one)?.cmp(&said(&other)?);
    let (longer, shorter) = match order {
        Ordering::Less => (&other, &one),
        _ => (&one, &other),
    };
    let nothing = |value: &Value| match value {
        Value::Null | Value::Bool(false) => true,
        Value::Array(items) => items.is_empty(),
        Value::Object(fields) => fields.is_empty(),
        Value::String(text) => text.is_empty(),
        _ => false,
    };
    let has = |part: &str| {
        let (long, short) = (longer.get(part), shorter.get(part));
        match (long, short) {
            (Some(Value::Array(long)), Some(Value::Array(short))) => long.starts_with(short),
            // Not saved while there is none: a chat with more messages only went on.
            (_, None) if part == "cutThoughts" && order != Ordering::Equal => true,
            (_, None) => long.is_none_or(nothing),
            (_, Some(short)) => long == Some(short) || nothing(short) && long.is_none(),
        }
    };
    // A title that stood in for one is replaced as the chat goes on.
    let stood_in = ["standInTitle", "greetingTitle"]
        .iter()
        .any(|part| shorter.get(*part) == Some(&Value::Bool(true)));
    let whole = OF_THE_PERSON.iter().all(|part| has(part)) && (stood_in || has("title"));
    whole.then_some(order)
}

/// The version `one` of the chat at `path`, when `other` knows of something that the tools read and
/// `one` does not: with that too. An earlier Cortex drops it from a chat it saves, and the text that
/// was read is still in the messages.
pub(super) fn knowing_reads(path: &str, one: &[u8], other: &[u8]) -> Option<Vec<u8>> {
    if !path.starts_with(CHATS) {
        return None;
    }
    let read = |bytes| serde_json::from_slice::<Map<String, Value>>(bytes).ok();
    let reads = |chat: &Map<String, Value>| match chat.get("toolsRead") {
        Some(reads) => serde_json::from_value::<References>(reads.clone()).ok(),
        None => Some(References::default()),
    };
    let (mut one, other) = (read(one)?, read(other)?);
    let known = reads(&one)?;
    let all = known.clone().with(reads(&other)?);
    if all == known {
        return None;
    }
    one.insert("toolsRead".into(), serde_json::to_value(all).ok()?);
    serde_json::to_vec_pretty(&one).ok()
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
        let base = match path.starts_with("chat/artifact-store/") {
            true => OF_ARTIFACTS,
            false => FOLDER,
        };
        let rel = named(&Path::new(base).join(folder).join(path));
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
