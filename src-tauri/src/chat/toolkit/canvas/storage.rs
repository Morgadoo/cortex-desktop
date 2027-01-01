//! A mini app's `localStorage` (change `app-storage`): the stand-in put before its scripts, filled
//! with what it stored, and the saves that come back through the host. Whose data a save is comes
//! from the frame or window the host made, never from what the app says.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use cortex_artifacts::{ArtifactType, Envelope, Uuid7};
use cortex_store::artifacts::{AppData, ArtifactStore};
use serde::Serialize;

use crate::chat::error::ChatError;

/// Characters of keys and values one app may keep; the stand-in has the same number.
pub(in crate::chat) const APP_LIMIT: usize = 5_000_000;
/// Bytes all apps together may take on disk.
const TOTAL_LIMIT: u64 = 100 * 1024 * 1024;

const STAND_IN: &str = include_str!("storage.js");
/// Goes beside it in every app page: the download links (change `app-downloads`).
const DOWNLOADS: &str = include_str!("downloads.js");

type Kept = HashMap<(PathBuf, Uuid7), AppData>;

/// The data of temporary chats' apps, never written to disk; gone when Cortex quits.
#[derive(Default)]
pub(crate) struct Memory(Mutex<Kept>);

impl Memory {
    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What became of a save.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "outcome")]
pub(crate) enum SaveOutcome {
    Saved,
    /// Another copy saved since this one loaded: nothing was written.
    Stale,
    /// The app, or all apps together, would pass the limit.
    Full,
}

fn app(store: &ArtifactStore, id: &str) -> Result<(Uuid7, Envelope), ChatError> {
    let missing = || ChatError::Invalid("There is no such app.".into());
    let uuid: Uuid7 = id.parse().map_err(|_| missing())?;
    let envelope = store.load(&uuid)?;
    if envelope.artifact_type != ArtifactType::App {
        return Err(missing());
    }
    Ok((uuid, envelope))
}

/// Whether the app was made in a chat that is temporary now.
fn temporary(config_dir: &Path, envelope: &Envelope) -> bool {
    let chat = envelope
        .provenance
        .origin
        .as_ref()
        .and_then(|o| o.chat_id.as_ref());
    chat.is_some_and(|id| {
        cortex_store::store::load_conversation(config_dir, id.as_str()).is_ok_and(|c| c.temporary)
    })
}

fn current(
    config_dir: &Path,
    memory: &Memory,
    store: &ArtifactStore,
    uuid: Uuid7,
) -> Result<AppData, ChatError> {
    match memory.lock().get(&(config_dir.to_path_buf(), uuid)) {
        Some(data) => Ok(data.clone()),
        None => Ok(store.app_data(&uuid)?),
    }
}

/// What the app protocol answers for `path`, with the stand-in as the first script of a page of
/// an app. Anything else is passed on as it is.
pub(crate) fn served(
    config_dir: &Path,
    memory: &Memory,
    path: &str,
    response: tauri::http::Response<Vec<u8>>,
) -> tauri::http::Response<Vec<u8>> {
    with_stand_in(config_dir, path, response, |store, uuid| {
        current(config_dir, memory, store, uuid)
    })
}

/// What [`served`] gives to a person whose app saved only `values`: none, the first time.
pub(super) fn served_with(
    config_dir: &Path,
    path: &str,
    response: tauri::http::Response<Vec<u8>>,
    values: BTreeMap<String, String>,
) -> tauri::http::Response<Vec<u8>> {
    let data = AppData {
        values,
        ..AppData::default()
    };
    with_stand_in(config_dir, path, response, |_, _| Ok(data))
}

fn with_stand_in(
    config_dir: &Path,
    path: &str,
    response: tauri::http::Response<Vec<u8>>,
    saved: impl FnOnce(&ArtifactStore, Uuid7) -> Result<AppData, ChatError>,
) -> tauri::http::Response<Vec<u8>> {
    let page = response.status() == 200
        && response
            .headers()
            .get("Content-Type")
            .is_some_and(|t| t.as_bytes().starts_with(b"text/html"));
    let name = path
        .trim_start_matches('/')
        .split(['?', '/', '#'])
        .next()
        .unwrap_or_default();
    let (id, version) = name.split_once('@').unwrap_or((name, ""));
    let store = ArtifactStore::local(config_dir);
    let Some((uuid, envelope)) = page.then(|| app(&store, id).ok()).flatten() else {
        return response;
    };
    let data = saved(&store, uuid).unwrap_or_else(|e| {
        log::warn!("an app's saved data could not be read: {e}");
        AppData::default()
    });
    let (parts, body) = response.into_parts();
    let older = version
        .parse::<usize>()
        .is_ok_and(|n| n < envelope.versions.len());
    let html = stand_in(&String::from_utf8_lossy(&body), &data, older);
    tauri::http::Response::from_parts(parts, html.into_bytes())
}

/// The page with the stand-in holding `data`. `copy` names this loading of it; an `older` version
/// of the app reads the data and saves nothing.
fn stand_in(html: &str, data: &AppData, older: bool) -> String {
    let saved = serde_json::json!({
        "copy": uuid::Uuid::new_v4().simple().to_string(),
        "revision": data.revision,
        "values": data.values,
        "older": older,
    });
    // `<` escaped: a stored "</script>" must not end the element.
    let saved = saved.to_string().replace('<', "\\u003c");
    let script = format!("<script>{STAND_IN}({saved})</script><script>{DOWNLOADS}</script>");
    let at = after_opening(html);
    format!("{}{script}{}", &html[..at], &html[at..])
}

/// Where a first script goes: inside `<head>`, else after `<html>` or the doctype, so the page
/// keeps its rendering mode.
fn after_opening(html: &str) -> usize {
    let lower = html.to_ascii_lowercase();
    ["<head", "<html", "<!doctype"]
        .iter()
        .find_map(|tag| {
            let start = lower.match_indices(tag).map(|(i, _)| i).find(|&i| {
                matches!(
                    lower.as_bytes().get(i + tag.len()),
                    Some(b'>' | b' ' | b'\n' | b'\r' | b'\t' | b'/')
                )
            })?;
            Some(start + lower[start..].find('>')? + 1)
        })
        .unwrap_or(0)
}

/// Takes what `copy` of app `id` holds now, having loaded `revision`.
pub(in crate::chat) fn save(
    config_dir: &Path,
    memory: &Memory,
    id: &str,
    copy: &str,
    revision: u64,
    sequence: u64,
    values: BTreeMap<String, String>,
) -> Result<SaveOutcome, ChatError> {
    let store = ArtifactStore::local(config_dir);
    let (uuid, envelope) = app(&store, id)?;
    let next = AppData {
        values: values.clone(),
        ..Default::default()
    };
    if next.size() > APP_LIMIT {
        return Ok(SaveOutcome::Full);
    }
    let key = (config_dir.to_path_buf(), uuid);
    if temporary(config_dir, &envelope) {
        let others: usize = memory
            .lock()
            .iter()
            .filter(|(k, _)| **k != key)
            .map(|(_, d)| d.size())
            .sum();
        if (others + next.size()) as u64 > TOTAL_LIMIT {
            return Ok(SaveOutcome::Full);
        }
        let start = current(config_dir, memory, &store, uuid)?;
        let mut held = memory.lock();
        let data = held.entry(key).or_insert(start);
        return Ok(outcome(data.replace(copy, revision, sequence, values)));
    }
    let bytes: usize = values.iter().map(|(k, v)| k.len() + v.len()).sum();
    if store.app_data_bytes(&uuid) + bytes as u64 > TOTAL_LIMIT {
        return Ok(SaveOutcome::Full);
    }
    // A chat that was kept: what was in memory is where this save starts from.
    let kept = memory.lock().remove(&key);
    let written = store.change_app_data(&uuid, |data| {
        if let Some(kept) = kept {
            *data = kept;
        }
        data.replace(copy, revision, sequence, values)
    })?;
    Ok(outcome(written.is_some()))
}

fn outcome(saved: bool) -> SaveOutcome {
    if saved {
        SaveOutcome::Saved
    } else {
        SaveOutcome::Stale
    }
}

/// The characters app `id` keeps.
pub(in crate::chat) fn size(
    config_dir: &Path,
    memory: &Memory,
    id: &str,
) -> Result<usize, ChatError> {
    let store = ArtifactStore::local(config_dir);
    let (uuid, _) = app(&store, id)?;
    Ok(current(config_dir, memory, &store, uuid)?.size())
}

/// Clears what app `id` keeps; its open copies may not write it back.
pub(in crate::chat) fn clear(
    config_dir: &Path,
    memory: &Memory,
    id: &str,
) -> Result<(), ChatError> {
    let store = ArtifactStore::local(config_dir);
    let (uuid, envelope) = app(&store, id)?;
    let key = (config_dir.to_path_buf(), uuid);
    if temporary(config_dir, &envelope) {
        let start = current(config_dir, memory, &store, uuid)?;
        memory.lock().entry(key).or_insert(start).clear();
        return Ok(());
    }
    memory.lock().remove(&key);
    store.change_app_data(&uuid, |data| {
        data.clear();
        true
    })?;
    Ok(())
}

#[cfg(test)]
#[path = "storage_tests.rs"]
mod tests;
