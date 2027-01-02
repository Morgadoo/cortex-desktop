//! Picker grants, scoped note access and user-only undo for assistant writes.
use super::{kept_notes::KeptNotes, project_notebook::stored::changed_by, project_search};
use crate::chat::{artifact_gate::Gate, store, tool_names::*, ChatState};
use cortex_vault::{Save, Vault};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub(crate) struct Session {
    pub id: String,
    pub vault: Mutex<Vault>,
}
pub(crate) type Active = Mutex<Option<Arc<Session>>>;

#[derive(Serialize, Deserialize)]
pub(crate) struct Grant {
    pub id: String,
    pub root: PathBuf,
}

pub(super) fn metadata(dir: &Path, project: &str) -> PathBuf {
    use sha2::{Digest, Sha256};
    store::chat_dir(dir)
        .join("project-notes")
        .join(format!("{:x}.json", Sha256::digest(project)))
}

pub(crate) fn grant(dir: &Path, project: &str) -> Option<Grant> {
    store::read_json::<Option<Grant>>(&metadata(dir, project)).flatten()
}

pub(crate) fn attach(
    dir: &Path,
    project: &str,
    root: Option<PathBuf>,
) -> Result<Option<String>, crate::chat::error::ChatError> {
    let _grant = cortex_store::file_lock::hold(&metadata(dir, project));
    if root.is_none() {
        use crate::support::settings_file::{read_json, Storage};
        if let Some(grant) =
            read_json::<Option<Grant>>(&metadata(dir, project), Storage::Sealed)?.flatten()
        {
            super::project_notebook::stored::import_edits(dir, project, &grant.root)?;
        }
    }
    let value = root.map(|root| Grant {
        id: uuid::Uuid::new_v4().to_string(),
        root,
    });
    store::write_json(&metadata(dir, project), &value)?;
    Ok(value.map(|grant| grant.id))
}

/// A failed first publication has no complete snapshot to import.
pub(crate) fn rollback_attach(
    dir: &Path,
    project: &str,
    id: &str,
) -> Result<(), crate::support::error::StoreError> {
    let path = metadata(dir, project);
    let _grant = cortex_store::file_lock::hold(&path);
    if grant(dir, project).is_some_and(|g| g.id == id) {
        store::write_json(&path, &None::<Grant>)?;
    }
    Ok(())
}

impl Grant {
    pub fn open(&self, dir: &Path) -> Option<Arc<Session>> {
        if self.root.canonicalize().ok()? != self.root {
            return None;
        }
        Some(Arc::new(Session {
            id: self.id.clone(),
            vault: Mutex::new(Vault::open(&self.root, dir).ok()?),
        }))
    }
}

pub(crate) fn session(
    state: &ChatState,
    dir: &Path,
    project: Option<&str>,
) -> Option<Arc<Session>> {
    match project {
        Some(id) => grant(dir, id)?.open(dir),
        None => state.part::<Active>().lock().ok()?.clone(),
    }
}

struct Edit {
    source: String,
    project: Option<String>,
    path: String,
    previous: Option<String>,
    expected: String,
}
type History = Mutex<HashMap<String, Edit>>;

pub(crate) fn undo(state: &ChatState, dir: &Path, id: &str) -> Option<()> {
    let history = state.part::<History>();
    let mut edits = history.lock().ok()?;
    let edit = edits.get(id)?;
    let current = session(state, dir, edit.project.as_deref())?;
    if current.id != edit.source {
        return None;
    }
    current
        .vault
        .lock()
        .ok()?
        .restore(&edit.path, &edit.expected, edit.previous.as_deref())
        .ok()?;
    edits.remove(id);
    Some(())
}

pub(crate) async fn run(
    state: &ChatState,
    dir: &Path,
    project: Option<&str>,
    source: &str,
    name: &str,
    args: &Value,
    (gate, chat): (&Gate, &str),
) -> Option<Value> {
    let current = session(state, dir, project).filter(|s| s.id == source)?;
    let root = current.vault.lock().ok()?.root().to_path_buf();
    let kept = KeptNotes::now(dir, &root);
    let arg = |key: &str| args.get(key)?.as_str();
    if name == NOTES_SEARCH {
        let query = arg("query")?.trim();
        if query.is_empty() {
            return None;
        }
        let docs = project_search::note_docs(&current, |p, text| kept.may(gate, p, text));
        let found = project_search::notes(dir, &current, query, docs).await;
        kept.gave_all(gate, &current, found.iter().filter_map(|f| f.origin.note()));
        let found = found.iter().map(|f| f.to_json()).collect::<Vec<_>>();
        return Some(json!({"results":found,"note":gate.unread()}));
    }
    let path = arg("path")?;
    if name == NOTES_READ {
        let note = current.vault.lock().ok()?.read(path).ok()?;
        if !kept.may(gate, path, &note.text) {
            return None;
        }
        kept.gave(gate, path, &note.text);
        return Some(
            json!({"hash":note.hash,"results":[{"kind":"note","path":path,"source":source,"line":1,"hash":note.hash,"text":note.text,"cite":project_search::note_cite(source,path,1)}]}),
        );
    }
    let text = arg("text")?;
    // Neither lock is held while this waits for the project's. What another program writes after it
    // is seen by the hash, or by the file being there.
    let now = current.vault.lock().ok()?.read(path);
    if now.is_ok_and(|note| !kept.may(gate, path, &note.text)) {
        return None;
    }
    changed_by(dir, &root, path, chat).ok()?;
    let history = state.part::<History>();
    let mut edits = history.lock().ok()?;
    let mut vault = current.vault.lock().ok()?;
    let (saved, previous) = if name == NOTES_CREATE {
        (vault.create_with_text(path, text.into()).ok()?, None)
    } else {
        let base = vault.read(path).ok()?;
        if base.hash != arg("hash")? {
            return None;
        }
        let range = match name {
            NOTES_APPEND => base.text.len()..base.text.len(),
            NOTES_PATCH => {
                let old = arg("old")?;
                if old.is_empty() || base.text.find(old) != base.text.rfind(old) {
                    return None;
                }
                let start = base.text.find(old)?;
                start..start + old.len()
            }
            _ => return None,
        };
        match vault.patch(path, &base, range, text).ok()? {
            Save::Saved(saved) => (saved, Some(base.text)),
            Save::Unchanged => return Some(json!({"hash":base.hash,"unchanged":true})),
            Save::Conflict { .. } => return None,
        }
    };
    let id = uuid::Uuid::new_v4().to_string();
    edits.insert(
        id.clone(),
        Edit {
            source: source.into(),
            project: project.map(str::to_owned),
            path: path.into(),
            previous,
            expected: saved.hash.clone(),
        },
    );
    Some(json!({"path":path,"hash":saved.hash,"undo":id}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn vault_notes_create_patch_and_undo_respect_the_grant_and_revision() {
        let state = ChatState::default();
        let data = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let dir = data.path();
        attach(dir, "p", Some(root.path().canonicalize().unwrap())).unwrap();
        let source = grant(dir, "p").unwrap().id;
        let path = root.path().join("Draft.md");
        let create = json!({"path":"Draft.md","text":"# Draft\nCafé"});
        let project = Some("p");
        let gate = Gate::new(crate::chat::artifact_gate::Reader::Cloud);
        let by = (&gate, "chat");
        assert!(run(&state, dir, project, "old", NOTES_CREATE, &create, by)
            .await
            .is_none());
        let created = run(&state, dir, project, &source, NOTES_CREATE, &create, by)
            .await
            .unwrap();
        assert!(
            run(&state, dir, project, &source, NOTES_CREATE, &create, by)
                .await
                .is_none()
        );
        let read = run(&state, dir, project, &source, NOTES_READ, &create, by)
            .await
            .unwrap();
        assert_eq!(read["hash"], created["hash"]);
        let patch = json!({"path":"Draft.md","old":"Café","text":"Chá","hash":read["hash"]});
        let changed = run(&state, dir, project, &source, NOTES_PATCH, &patch, by)
            .await
            .unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# Draft\nChá");
        assert!(run(&state, dir, project, &source, NOTES_APPEND, &patch, by)
            .await
            .is_none());
        let id = created["undo"].as_str().unwrap();
        assert!(undo(&state, dir, id).is_none());
        undo(&state, dir, changed["undo"].as_str().unwrap()).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# Draft\nCafé");
        undo(&state, dir, id).unwrap();
        assert!(!path.exists());
        attach(dir, "p", None).unwrap();
        assert!(
            run(&state, dir, project, &source, NOTES_CREATE, &create, by)
                .await
                .is_none()
        );
    }
}
