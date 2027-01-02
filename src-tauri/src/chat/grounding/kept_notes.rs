//! Whether a note in a folder holds a section or a decision of a project that stays on this computer
//! (R5.10). A note has no class: it is known by its place, by its name or by what it says.

use std::{collections::BTreeSet, path::Path, sync::Arc};

use cortex_artifacts::{ArtifactType, Classification::Confidential, Envelope};
use cortex_store::index;

use super::notes::{self, Session};
use super::project_notebook::origins::{said, Said, KNOWN_BY};
use super::project_notebook::{stored as notebook, Notebook, Record};
use crate::chat::{
    artifact_gate::Gate, artifacts::ArtifactStore, decision_log::stored as log, error::ChatError,
    kept_here::Chats,
};

pub(crate) struct KeptNotes<'a> {
    chats: Chats<'a>,
    entries: Vec<(Arc<Envelope>, Arc<Entry>)>,
    /// Those of `entries` that stay here now: with none, no note is compared.
    kept: Vec<Arc<Entry>>,
    /// Why nothing of this folder goes elsewhere: a notebook or a log that it may hold cannot be read.
    unread: Option<String>,
}

struct Entry {
    /// The place of a page, or what the name of a file starts with: a decision's id, and a notebook's
    /// for the copies of its versions.
    name: String,
    said: Said,
    chats: BTreeSet<String>,
}

impl Entry {
    fn new(name: &str, text: &str, chats: BTreeSet<String>) -> Arc<Self> {
        let (name, said) = (name.to_string(), said(text));
        Arc::new(Entry { name, said, chats })
    }
}

/// What an artifact says in its versions: of a notebook all, for the person may have kept a copy of an
/// earlier one. Nothing for the other kinds.
struct Saved {
    of: Arc<Envelope>,
    entries: Vec<Arc<Entry>>,
    last: Record,
}

impl Saved {
    fn load(store: &ArtifactStore, manifest: &Path) -> Result<Arc<Self>, ChatError> {
        let of = Arc::new(store.envelope_at(manifest)?);
        let (mut entries, mut last) = (Vec::new(), Record::default());
        if of.artifact_type == ArtifactType::Decision {
            for d in log::head(store, &of)?.decisions {
                let chats = d.chat().map(str::to_string).into_iter().collect();
                entries.push(Entry::new(&d.id, &d.text, chats));
            }
        }
        if of.artifact_type == ArtifactType::ProjectNotebook {
            let (id, mut seen) = (of.id.to_string(), BTreeSet::new());
            for n in 1..=of.versions.len() {
                let (text, record) = notebook::version_files(store, &of, n)?;
                for (heading, body) in Notebook::parse(&text).parts() {
                    let chats = record.chats(heading);
                    if seen.insert((body.to_string(), chats.clone())) {
                        entries.push(Entry::new(&id, body, chats));
                    }
                }
                last = record;
            }
        }
        Ok(Arc::new(Saved { of, entries, last }))
    }
}

/// Why the folder `root` is closed while the artifact at `manifest` cannot be read: it is its project's,
/// or has pages of it. All are when it may be a log and does not say of which project.
fn closes(dir: &Path, root: &Path, store: &ArtifactStore, manifest: &Path) -> Option<String> {
    let says = crate::chat::at_rest::read(manifest).unwrap_or_default();
    let says = String::from_utf8_lossy(&says);
    let field = |key: &str| {
        let mut rest = says.split_once(&format!("\"{key}\""))?.1.splitn(3, '"');
        let (_, value, _) = (rest.next()?, rest.next()?, rest.next()?);
        Some(value)
    };
    let (kind, project) = (field("type"), field("projectId"));
    if !matches!(kind, None | Some("project-notebook" | "decision")) {
        return None;
    }
    let granted = |id: &str| notes::grant(dir, id).is_some_and(|grant| grant.root == root);
    let id = manifest.parent()?.file_name()?.to_string_lossy();
    let of_this = project.is_some_and(granted) || notebook::has_pages(dir, root, &id);
    let why = match project {
        _ if of_this => "No note of this folder was read: a notebook or the decisions that belong to it cannot be read, so Cortex cannot tell what is confidential.",
        None if kind != Some("project-notebook") => "No note was read: a project’s decisions cannot be read, and the file does not say which project’s, so Cortex cannot tell what is confidential in any folder.",
        _ => return None,
    };
    // The manifest is whole when what it names is not.
    let at = store
        .envelope_at(manifest)
        .map_or(manifest, |_| store.root());
    let at = at.strip_prefix(dir).unwrap_or(at).display();
    Some(format!("{why} Put a good copy back in Cortex’s data folder, at {at}, or sync with a device that has one."))
}

/// Whether an entry is in the note at `path`.
fn holds(path: &str, text: &str) -> impl Fn(&Entry) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path).to_string();
    let properties = text.strip_prefix("---\n");
    let body = properties.and_then(|t| Some(t.split_once("\n---\n")?.1));
    let (mut whole, lines) = said(text);
    if let Some(body) = body {
        whole = said(body).0;
    }
    let path = path.to_string();
    let known = |line: &String| line.chars().count() >= KNOWN_BY;
    move |e: &Entry| {
        // An old log can have a decision without an id.
        !e.name.is_empty() && (path == e.name || file.starts_with(&e.name))
            || !whole.is_empty() && whole == e.said.0
            || e.said.1.intersection(&lines).any(known)
    }
}

impl<'a> KeptNotes<'a> {
    /// For the folder `root`, by the saved versions: one that is away closes nothing. What they say is
    /// kept in memory until they change.
    pub(crate) fn now(dir: &'a Path, root: &Path) -> Self {
        let (store, chats) = (ArtifactStore::local(dir), Chats::now(dir));
        let (mut entries, mut unread) = (Vec::new(), None);
        for manifest in store.manifests() {
            let key = format!("entries {}", manifest.display());
            let saved = index::kept(dir, &key, || Saved::load(&store, &manifest));
            let pages = |saved: &Saved| match saved.of.artifact_type {
                ArtifactType::ProjectNotebook => notebook::pages(dir, root, &saved.of),
                _ => Ok(Vec::new()),
            };
            match saved.and_then(|saved| Ok((pages(&saved)?, saved))) {
                Ok((pages, saved)) => {
                    let pages = pages.into_iter().map(|(heading, path, changed_by)| {
                        let mut chats = saved.last.chats(&heading);
                        chats.extend(changed_by);
                        Entry::new(&path, "", chats)
                    });
                    let all = saved.entries.iter().cloned().chain(pages);
                    entries.extend(all.map(|e| (saved.of.clone(), e)));
                }
                Err(_) => unread = unread.or_else(|| closes(dir, root, &store, &manifest)),
            }
        }
        let stays = |(of, e): &&(Arc<Envelope>, Arc<Entry>)| {
            of.classification.stays_here() || chats.stay(e.chats.iter().map(String::as_str))
        };
        let kept = entries.iter().filter(stays).map(|(_, e)| e.clone());
        KeptNotes {
            kept: kept.collect(),
            chats,
            entries,
            unread,
        }
    }

    /// Whether the folder has to be looked at for a reader elsewhere.
    pub(crate) fn any(&self) -> bool {
        self.unread.is_some() || !self.kept.is_empty()
    }

    pub(crate) fn stays(&self, path: &str, text: &str) -> bool {
        let held = || self.kept.iter().map(Arc::as_ref).any(holds(path, text));
        self.unread.is_some() || !self.kept.is_empty() && held()
    }

    /// Why the reader of `gate` gets nothing of this folder, which is then said to it and to the person.
    pub(crate) fn closed(&self, gate: &Gate) -> Option<&str> {
        let why = self
            .unread
            .as_deref()
            .filter(|_| !gate.admits(Confidential));
        why.inspect(|why| gate.cannot_read(why))
    }

    /// Whether the reader of `gate` may be given the note; else it is for it as if not there.
    pub(crate) fn may(&self, gate: &Gate, path: &str, text: &str) -> bool {
        gate.admits(Confidential) || self.closed(gate).is_none() && !self.stays(path, text)
    }

    /// The chats that what the note holds came from.
    pub(crate) fn chats(&self, path: &str, text: &str) -> Vec<String> {
        let holds = holds(path, text);
        let held = self.entries.iter().filter(|(_, e)| holds(e));
        held.flat_map(|(_, e)| e.chats.iter().cloned()).collect()
    }

    /// Remembers what the reader of `gate` was given with the note at `path`. It is compared also while
    /// nothing is confidential, because the chat follows the note when something is later.
    pub(crate) fn gave(&self, gate: &Gate, path: &str, text: &str) {
        if self.unread.is_some() {
            gate.pass("", Confidential, ());
        }
        let holds = holds(path, text);
        for (of, e) in self.entries.iter().filter(|(_, e)| holds(e)) {
            gate.pass_artifact(&of.id.to_string(), &of.title, of.classification, ());
            self.chats.gave(gate, e.chats.iter().map(String::as_str));
        }
    }

    /// [`Self::gave`] for the notes at `paths`, each once.
    pub(crate) fn gave_all<'p>(
        &self,
        gate: &Gate,
        session: &Session,
        paths: impl Iterator<Item = &'p str>,
    ) {
        for path in paths.collect::<BTreeSet<_>>() {
            let note = session.vault.lock().ok().and_then(|v| v.read(path).ok());
            self.gave(gate, path, &note.map(|n| n.text).unwrap_or_default());
        }
    }
}

#[cfg(test)]
mod tests;
