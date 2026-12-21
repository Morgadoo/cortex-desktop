//! Notes in the folder approved through the native picker.
use super::{config_dir, AppHandle, ChatState, State};
use base64::{engine::general_purpose::STANDARD, Engine};
use cortex_vault::{Resolution, Save, Snapshot, Vault};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::Emitter;
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub(crate) struct VaultTree {
    id: String,
    paths: Vec<String>,
    tags: BTreeSet<String>,
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub(crate) struct VaultNote {
    text: String,
    hash: String,
}

impl From<Snapshot> for VaultNote {
    fn from(s: Snapshot) -> Self {
        Self {
            text: s.text,
            hash: s.hash,
        }
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub(crate) struct VaultTarget {
    path: String,
    image: Option<String>,
}

use crate::chat::grounding::notes::{self, Active, Session};

#[tauri::command]
pub(crate) async fn chat_vault_undo(
    app: AppHandle,
    state: State<'_, ChatState>,
    id: String,
) -> Result<bool, String> {
    Ok(notes::undo(&state, &config_dir(&app)?, &id).is_some())
}

#[tauri::command]
pub(crate) async fn chat_project_notes(
    app: AppHandle,
    project: String,
    attach: Option<bool>,
) -> Result<Option<(String, String, Vec<String>)>, String> {
    let dir = config_dir(&app)?;
    if !crate::chat::store::load_projects(&dir)
        .iter()
        .any(|p| p.id == project)
    {
        return Err(String::new());
    }
    if attach == Some(true) {
        if let Some(path) = crate::support::dialogs::pick_folder(app.dialog().file()).await? {
            let path = path.into_path().map_err(|e| e.to_string())?;
            let root = crate::chat::code::local_folder(path.to_str().ok_or_else(String::new)?)
                .map_err(|e| e.to_string())?;
            Vault::open(&root, &dir).map_err(|e| e.to_string())?;
            notes::attach(&dir, &project, Some(root)).map_err(|e| e.to_string())?;
        }
    } else if attach == Some(false) {
        notes::attach(&dir, &project, None).map_err(|e| e.to_string())?;
    }
    let Some(grant) = notes::grant(&dir, &project) else {
        return Ok(None);
    };
    if let Err(error) = crate::chat::project_notebook::stored::load(
        &crate::chat::artifacts::ArtifactStore::local(&dir),
        &project,
    ) {
        if attach == Some(true) {
            notes::attach(&dir, &project, None).map_err(|e| e.to_string())?;
        }
        return Err(error.into());
    }
    let paths = grant
        .open(&dir)
        .and_then(|s| s.tree("").ok())
        .map(|tree| tree.paths)
        .unwrap_or_default();
    Ok(Some((
        grant.id,
        grant
            .root
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        paths,
    )))
}

#[tauri::command]
pub(crate) async fn chat_vault_citation(
    app: AppHandle,
    state: State<'_, ChatState>,
    project: Option<String>,
    source: String,
    path: String,
    hash: Option<String>,
) -> Result<Option<String>, String> {
    let Some(current) =
        notes::session(&state, &config_dir(&app)?, project.as_deref()).filter(|s| s.id == source)
    else {
        return Ok(None);
    };
    let vault = current.vault.lock().map_err(|e| e.to_string())?;
    Ok(vault
        .read(&path)
        .ok()
        .filter(|s| hash.is_none_or(|h| h == s.hash))
        .map(|s| s.text))
}

#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub(crate) struct VaultPanels {
    types: BTreeMap<String, String>,
    daily: BTreeMap<String, String>,
    templates: BTreeMap<String, String>,
    tagged: BTreeMap<String, Vec<String>>,
}

fn panels(vault: &Vault) -> VaultPanels {
    let settings = &vault.settings;
    let strings = |value: &serde_json::Value, keys: &[&str]| {
        value
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| keys.is_empty() || keys.contains(&k.as_str()))
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
            .collect()
    };
    let mut tagged = BTreeMap::<String, Vec<String>>::new();
    for (path, entry) in vault.files() {
        if let Some(note) = &entry.note {
            for tag in &note.tags {
                tagged.entry(tag.clone()).or_default().push(path.clone());
            }
        }
    }
    VaultPanels {
        types: strings(&settings.types["types"], &[]),
        daily: strings(&settings.daily_notes, &["folder", "format", "template"]),
        templates: strings(&settings.templates, &["folder", "dateFormat", "timeFormat"]),
        tagged,
    }
}

#[tauri::command]
pub(crate) async fn chat_vault_panels(
    state: State<'_, ChatState>,
    id: String,
) -> Result<VaultPanels, String> {
    let session = active(&state, Some(&id))?;
    let vault = session.vault.lock().map_err(|e| e.to_string())?;
    Ok(panels(&vault))
}

#[tauri::command]
pub(crate) async fn chat_vault_mentions(
    state: State<'_, ChatState>,
    id: String,
    path: String,
) -> Result<Vec<(String, u32, bool)>, String> {
    let session = active(&state, Some(&id))?;
    tokio::task::spawn_blocking(move || {
        let vault = session.vault.lock().map_err(|e| e.to_string())?;
        vault.mentions(&path).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn chat_vault_daily(
    state: State<'_, ChatState>,
    id: String,
    path: String,
    initial: String,
) -> Result<VaultNote, String> {
    let session = active(&state, Some(&id))?;
    let mut vault = session.vault.lock().map_err(|e| e.to_string())?;
    vault
        .daily(&path, &initial)
        .map(Into::into)
        .map_err(|e| e.to_string())
}

fn active(state: &ChatState, id: Option<&str>) -> Result<Arc<Session>, String> {
    state
        .part::<Active>()
        .lock()
        .map_err(|e| e.to_string())?
        .as_ref()
        .filter(|s| id.is_none_or(|id| s.id == id))
        .cloned()
        .ok_or_else(String::new)
}

impl Session {
    fn tree(&self, query: &str) -> Result<VaultTree, String> {
        let vault = self.vault.lock().map_err(|e| e.to_string())?;
        let mut paths = Vec::new();
        let mut tags = BTreeSet::new();
        let query = query.to_lowercase();
        for (path, entry) in vault.files() {
            if let Some(note) = &entry.note {
                tags.extend(note.tags.iter().cloned());
                if query.is_empty()
                    || path.to_lowercase().contains(&query)
                    || note
                        .aliases
                        .iter()
                        .any(|a| a.to_lowercase().contains(&query))
                {
                    paths.push(path.clone());
                }
            }
        }
        Ok(VaultTree {
            id: self.id.clone(),
            paths,
            tags,
        })
    }
}

fn open(root: &Path, data: &Path, create: Option<String>) -> io::Result<Arc<Session>> {
    let mut folder =
        crate::chat::code::local_folder(root.to_str().ok_or(io::ErrorKind::InvalidInput)?)
            .map_err(|_| io::ErrorKind::InvalidInput)?;
    if let Some(name) = create {
        if name.trim().is_empty() || name.starts_with('.') || name.contains(['/', '\\', ':']) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        folder.push(name);
        std::fs::create_dir(&folder)?;
    }
    Ok(Arc::new(Session {
        id: uuid::Uuid::new_v4().to_string(),
        vault: Mutex::new(Vault::open(&folder, data)?),
    }))
}

#[tauri::command]
pub(crate) async fn chat_vault_open(
    app: AppHandle,
    state: State<'_, ChatState>,
    create: Option<String>,
) -> Result<Option<VaultTree>, String> {
    let Some(path) = crate::support::dialogs::pick_folder(app.dialog().file()).await? else {
        return Ok(None);
    };
    let root = path.into_path().map_err(|e| e.to_string())?;
    let data = config_dir(&app)?;
    let slot = state.part::<Active>();
    tokio::task::spawn_blocking(move || {
        let session = open(&root, &data, create).map_err(|e| e.to_string())?;
        let changes = session
            .vault
            .lock()
            .map_err(|e| e.to_string())?
            .watch()
            .map_err(|e| e.to_string())?;
        let weak = Arc::downgrade(&session);
        let tree = session.tree("")?;
        std::thread::Builder::new()
            .name("notes".into())
            .spawn(move || {
                while let Some(session) = weak.upgrade() {
                    let Ok(mut vault) = session.vault.lock() else {
                        break;
                    };
                    let changed = changes.wait(&mut vault, Duration::from_millis(10));
                    drop(vault);
                    if !matches!(changed, Ok(ref paths) if paths.is_empty()) {
                        // Send no paths, contents or session identifiers to other windows.
                        let _ = app.emit("vault-changed", ());
                    }
                    if changed.is_err() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
            })
            .map_err(|e| e.to_string())?;
        *slot.lock().map_err(|e| e.to_string())? = Some(session);
        Ok(Some(tree))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
pub(crate) struct CardResults {
    chats: Vec<crate::chat::index::Hit>,
    notes: Vec<(String, String, usize, String)>,
    files: Vec<String>,
}

/// Only an accepted search card reaches here. No excerpts or paths supplied by the model.
#[tauri::command]
pub(crate) async fn chat_vault_search(
    app: AppHandle,
    state: State<'_, ChatState>,
    query: String,
) -> Result<CardResults, String> {
    let dir = config_dir(&app)?;
    let session = active(&state, None).ok();
    let source = session.as_ref().map(|s| s.id.clone());
    let term = query.clone();
    let (mut chats, mut notes, mut files) = tokio::task::spawn_blocking(move || {
        let chats = crate::chat::index::search(&dir, &term, 10);
        let Some(session) = session else {
            return (chats, Vec::new(), Vec::new());
        };
        let notes = crate::chat::grounding::project_search::note_locations(&session, &term);
        let needle = term.trim().to_lowercase();
        let files = session
            .vault
            .lock()
            .map(|v| {
                v.files()
                    .iter()
                    .filter(|(path, e)| {
                        e.note.is_none()
                            && !needle.is_empty()
                            && path.to_lowercase().contains(&needle)
                    })
                    .take(6)
                    .map(|(path, _)| path.clone())
                    .collect()
            })
            .unwrap_or_default();
        (chats, notes, files)
    })
    .await
    .map_err(|e| e.to_string())?;
    let docs: Vec<String> = chats
        .iter()
        .map(|h| format!("Chat: {} {}", h.title, h.snippet))
        .chain(
            notes
                .iter()
                .map(|(_, path, _, _, excerpt)| format!("Note: {excerpt} ({path})")),
        )
        .chain(files.iter().map(|p| format!("File: {p}")))
        .collect();
    if let Some(mask) = crate::chat::decisor::cards::flash::relevant(&query, &docs).await {
        let mut keep = mask.into_iter();
        chats.retain(|_| keep.next().unwrap_or(false));
        notes.retain(|_| keep.next().unwrap_or(false));
        files.retain(|_| keep.next().unwrap_or(false));
    }
    if source.is_some_and(|id| active(&state, Some(&id)).is_err()) {
        notes.clear();
        files.clear();
    }
    Ok(CardResults {
        chats,
        notes: notes
            .into_iter()
            .map(|(id, p, l, h, _)| (id, p, l, h))
            .collect(),
        files,
    })
}

#[tauri::command]
pub(crate) async fn chat_vault_tree(
    state: State<'_, ChatState>,
    query: String,
) -> Result<Option<VaultTree>, String> {
    let Ok(session) = active(&state, None) else {
        return Ok(None);
    };
    session.tree(&query).map(Some)
}

#[tauri::command]
pub(crate) async fn chat_vault_read(
    state: State<'_, ChatState>,
    id: String,
    path: String,
    create: bool,
) -> Result<VaultNote, String> {
    let session = active(&state, Some(&id))?;
    let mut vault = session.vault.lock().map_err(|e| e.to_string())?;
    if create {
        vault.create_note(&path)
    } else {
        vault.read(&path)
    }
    .map(Into::into)
    .map_err(|e| e.to_string())
}

fn patch(
    vault: &mut Vault,
    path: &str,
    base: VaultNote,
    start: usize,
    end: usize,
    text: &str,
) -> io::Result<Option<VaultNote>> {
    let base = Snapshot {
        text: base.text,
        hash: base.hash,
    };
    Ok(match vault.patch(path, &base, start..end, text)? {
        Save::Saved(note) => Some(note.into()),
        Save::Unchanged => Some(base.into()),
        Save::Conflict { .. } => None,
    })
}

#[tauri::command]
pub(crate) async fn chat_vault_patch(
    state: State<'_, ChatState>,
    id: String,
    path: String,
    base: VaultNote,
    start: usize,
    end: usize,
    text: String,
) -> Result<Option<VaultNote>, String> {
    let session = active(&state, Some(&id))?;
    let mut vault = session.vault.lock().map_err(|e| e.to_string())?;
    patch(&mut vault, &path, base, start, end, &text).map_err(|e| e.to_string())
}

fn resolve(vault: &Vault, from: &str, source: &str) -> Option<VaultTarget> {
    let note = cortex_vault::parse(source);
    let link = note.links.first()?;
    let Resolution::Found(path) = vault.resolve(from, link) else {
        return None;
    };
    let image = if vault.files().get(path)?.note.is_some() {
        None
    } else {
        let ext = path.rsplit_once('.')?.1.to_lowercase();
        let kind = match ext.as_str() {
            "jpg" | "jpeg" => "jpeg",
            "png" | "gif" | "webp" => &ext,
            _ => return None,
        };
        Some(format!(
            "data:image/{kind};base64,{}",
            STANDARD.encode(vault.attachment(path).ok()?)
        ))
    };
    Some(VaultTarget {
        path: path.into(),
        image,
    })
}

#[tauri::command]
pub(crate) async fn chat_vault_resolve(
    state: State<'_, ChatState>,
    id: String,
    from: String,
    source: String,
) -> Result<Option<VaultTarget>, String> {
    let session = active(&state, Some(&id))?;
    let vault = session.vault.lock().map_err(|e| e.to_string())?;
    Ok(resolve(&vault, &from, &source))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    #[ignore = "manual local search benchmark"]
    fn perf_collection_search() {
        use crate::chat::store::{save_conversation, Conversation};
        use std::time::Instant;
        let notes = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        for i in 0..1000 {
            let title = format!("audit{i}");
            fs::write(notes.path().join(format!("{title}.md")), "# Item").unwrap();
            let mut chat = Conversation::new(title.clone(), None, None);
            chat.title = title;
            chat.messages
                .push(rig_core::completion::Message::user("fixture ".repeat(75)));
            save_conversation(data.path(), &chat).unwrap();
        }
        let session = open(notes.path(), data.path(), None).unwrap();
        for _ in 0..6 {
            let start = Instant::now();
            let tree = session.tree("audit999").unwrap();
            let notes = start.elapsed();
            let start = Instant::now();
            let hits = crate::chat::index::search_chats(data.path(), "audit999");
            let chats = start.elapsed();
            assert_eq!(tree.paths, ["audit999.md"]);
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].id, "audit999");
            println!("notes={notes:?} chats={chats:?}");
        }
    }

    #[test]
    fn panels_only_share_note_settings_and_tagged_paths() {
        let root = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let dir = root.path().join(".obsidian");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("types.json"), r#"{"types":{"done":"checkbox"}}"#).unwrap();
        fs::write(
            dir.join("daily-notes.json"),
            r#"{"folder":"Days","format":"YYYY/DD","template":"Start","other":"skip"}"#,
        )
        .unwrap();
        fs::write(dir.join("templates.json"), r#"{"folder":"Templates"}"#).unwrap();
        fs::write(root.path().join("A.md"), "#Work/Day #work/day").unwrap();
        let vault = Vault::open(root.path(), data.path()).unwrap();
        let data = panels(&vault);
        assert_eq!(data.types["done"], "checkbox");
        assert_eq!(data.daily.len(), 3);
        assert_eq!(data.templates["folder"], "Templates");
        assert_eq!(data.tagged["work/day"], ["A.md"]);
    }

    #[test]
    fn vault_commands_preserve_bytes_and_reject_stale_edits() {
        let root = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let session = open(root.path(), data.path(), Some("Notes".into())).unwrap();
        let file = root.path().join("Notes/A.md");
        let original = "\u{feff}---\r\nx: é\r\n---\r\n#work\r\n";
        fs::write(&file, original).unwrap();
        fs::write(root.path().join("Notes/pic.png"), b"png").unwrap();
        let mut v = session.vault.lock().unwrap();
        v.create_note("B.md").unwrap();
        assert!(v.create_note("A.md").is_err());
        assert!(v.create_note("../bad.md").is_err());
        assert_eq!(resolve(&v, "B.md", "[[A]]").unwrap().path, "A.md");
        assert_eq!(
            resolve(&v, "B.md", "![[pic.png]]")
                .unwrap()
                .image
                .as_deref(),
            Some("data:image/png;base64,cG5n")
        );
        assert!(resolve(&v, "B.md", "![[../private.png]]").is_none());
        let base = v.read("A.md").unwrap().into();
        let base = patch(&mut v, "A.md", base, 0, 0, "").unwrap().unwrap();
        assert_eq!(fs::read(&file).unwrap(), original.as_bytes());
        let base = patch(&mut v, "A.md", base, original.len(), original.len(), "ok")
            .unwrap()
            .unwrap();
        assert_eq!(base.text, format!("{original}ok"));
        fs::write(&file, "external").unwrap();
        assert!(patch(&mut v, "A.md", base, 0, 0, "mine").unwrap().is_none());
        assert_eq!(fs::read_to_string(file).unwrap(), "external");
        drop(v);
        assert_eq!(session.tree("a").unwrap().paths, ["A.md"]);
    }
}
