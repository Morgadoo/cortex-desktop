//! What chats made (Onyx's Craft outputs, LobeHub's resource library): canvases, apps and
//! sheets (artifacts in the artifact store), and the files left in a chat's workspace by code it
//! ran or images it generated.
//! One chat's outputs fill its Outputs panel; everyone's fill the Resources page.

use std::path::Path;

use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub conversation_id: String,
    /// `document`, `app`, `sheet`, `image` or `file`.
    pub kind: String,
    pub title: String,
    /// The canvas id, or the file's path inside the workspace.
    pub id: String,
    pub bytes: u64,
    pub at: Option<DateTime<Utc>>,
}

const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "svg"];
const VIDEO_EXTS: &[&str] = &["mp4", "webm", "mov"];
/// Files listed per workspace.
const MAX_FILES: usize = 300;

fn walk(base: &Path, dir: &Path, depth: usize, out: &mut Vec<(String, std::fs::Metadata)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        if out.len() >= MAX_FILES {
            return;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        // Hidden files, caches and environments are not outputs.
        if name.starts_with('.')
            || matches!(
                name.as_str(),
                "__pycache__" | "node_modules" | "venv" | ".venv"
            )
        {
            continue;
        }
        let path = e.path();
        let Ok(meta) = e.metadata() else { continue };
        if meta.is_dir() {
            if depth < 4 {
                walk(base, &path, depth + 1, out);
            }
        } else if let Ok(rel) = path.strip_prefix(base) {
            out.push((rel.to_string_lossy().replace('\\', "/"), meta));
        }
    }
}

/// The files in a chat's workspace.
pub(in crate::chat::toolkit) fn files(config_dir: &Path, conversation_id: &str) -> Vec<Output> {
    let Ok(dir) = crate::chat::sandbox::workspace(config_dir, conversation_id) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    walk(&dir, &dir, 0, &mut found);
    // The files the person attached are there while a program runs; the chat did not make them.
    let attached = crate::chat::sandbox::attached_in(config_dir, conversation_id);
    found.retain(|(path, _)| !attached(path));
    found
        .into_iter()
        .map(|(rel, meta)| {
            let ext = rel.rsplit('.').next().unwrap_or_default().to_lowercase();
            Output {
                conversation_id: conversation_id.to_string(),
                kind: if IMAGE_EXTS.contains(&ext.as_str()) {
                    "image"
                } else if VIDEO_EXTS.contains(&ext.as_str()) {
                    "video"
                } else {
                    "file"
                }
                .into(),
                title: rel.rsplit('/').next().unwrap_or(&rel).to_string(),
                id: rel,
                bytes: meta.len(),
                at: meta.modified().ok().map(DateTime::<Utc>::from),
            }
        })
        .collect()
}

/// The canvases in the artifact store, of one chat or of all: each from its manifest and its
/// current version's tree (sizes), without reading any content.
fn canvases(config_dir: &Path, chat: Option<&str>) -> Vec<Output> {
    let store = crate::chat::artifacts::ArtifactStore::local(config_dir);
    store
        .list()
        .into_iter()
        .filter_map(|e| {
            // A generated image is listed once, as its workspace file.
            let kind = crate::chat::canvas::kind_of(e.artifact_type).filter(|k| *k != "image")?;
            let conversation_id = e
                .provenance
                .origin
                .as_ref()
                .and_then(|o| o.chat_id.as_ref())
                .map(|c| c.to_string())
                .unwrap_or_default();
            if chat.is_some_and(|c| c != conversation_id) {
                return None;
            }
            let head = e.head_version()?;
            let bytes = store
                .tree(head)
                .map(|t| t.files().iter().map(|f| f.size).sum())
                .unwrap_or(0);
            Some(Output {
                conversation_id,
                kind: kind.into(),
                title: e.title.clone(),
                id: e.id.to_string(),
                bytes,
                at: Some(head.created.at()),
            })
        })
        .collect()
}

fn newest_first(mut out: Vec<Output>) -> Vec<Output> {
    out.sort_by_key(|a| std::cmp::Reverse(a.at));
    out
}

/// What one chat made.
pub(in crate::chat) fn for_conversation(config_dir: &Path, conversation_id: &str) -> Vec<Output> {
    let mut out = canvases(config_dir, Some(conversation_id));
    out.extend(files(config_dir, conversation_id));
    newest_first(out)
}

/// What every chat made.
pub(crate) fn all(config_dir: &Path) -> Vec<Output> {
    let mut out = canvases(config_dir, None);
    let sandbox = crate::chat::store::chat_dir(config_dir).join("sandbox");
    for entry in std::fs::read_dir(sandbox).into_iter().flatten().flatten() {
        let id = entry.file_name().to_string_lossy().into_owned();
        if crate::chat::store::valid_id(&id) {
            out.extend(files(config_dir, &id));
        }
    }
    newest_first(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outputs_gather_canvases_and_workspace_files() {
        let dir = tempfile::tempdir().unwrap();
        let ws = crate::chat::sandbox::workspace(dir.path(), "c1").unwrap();
        std::fs::create_dir_all(ws.join("images")).unwrap();
        std::fs::create_dir_all(ws.join("__pycache__")).unwrap();
        std::fs::write(ws.join("images/cat.png"), b"png").unwrap();
        std::fs::write(ws.join("report.csv"), b"a,b").unwrap();
        std::fs::write(ws.join(".hidden"), b"x").unwrap();
        std::fs::write(ws.join("__pycache__/x.pyc"), b"x").unwrap();
        crate::chat::canvas::write(dir.path(), "c1", None, Some("Plan"), "# Plan", "assistant")
            .unwrap();
        let mine = for_conversation(dir.path(), "c1");
        let mut kinds: Vec<(&str, &str)> = mine
            .iter()
            .map(|o| (o.kind.as_str(), o.title.as_str()))
            .collect();
        kinds.sort();
        assert_eq!(
            kinds,
            [
                ("document", "Plan"),
                ("file", "report.csv"),
                ("image", "cat.png")
            ]
        );
        assert_eq!(
            mine.iter().find(|o| o.kind == "image").unwrap().id,
            "images/cat.png"
        );
        // A canvas's size is its current version's, from the store.
        let plan = mine.iter().find(|o| o.kind == "document").unwrap();
        assert_eq!((plan.bytes, plan.at.is_some()), (6, true));
        assert_eq!(all(dir.path()).len(), 3);
        assert!(for_conversation(dir.path(), "other").is_empty());
    }

    #[test]
    fn images_are_not_listed_twice_in_outputs() {
        let dir = tempfile::tempdir().unwrap();
        let ws = crate::chat::sandbox::workspace(dir.path(), "c1").unwrap();
        std::fs::create_dir_all(ws.join("images")).unwrap();
        std::fs::write(ws.join("images/fox.png"), b"png").unwrap();
        crate::chat::canvas::create_image(dir.path(), "c1", "Fox", "png", b"png".to_vec()).unwrap();
        let mine = for_conversation(dir.path(), "c1");
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].id, "images/fox.png");
    }
}
