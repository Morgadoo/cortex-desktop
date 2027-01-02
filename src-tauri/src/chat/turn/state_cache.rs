//! The user's state as a turn reads it (projects, instructions, memories, knowledge pages, skills,
//! canvases, project notebooks, libraries, agents, tool definitions and the settings a turn depends on), parsed once
//! and reused by later turns until one of its files changes on disk (docs/performance.md).
//!
//! Each value is checked on every use against the stamps of the files it was made from
//! ([`cortex_store::file_cache`]), so a change by any writer reaches the next turn: this app, the
//! terminal mode in another process, sync, a restored version, or the user editing a file by
//! hand. Values come back shared; a turn that filters one (memories it turned off) clones it,
//! which is a copy in memory instead of a read, a decryption and a parse.
//!
//! The cache lives in the app's [`ChatState`](crate::chat::ChatState) for the life of the app, so
//! what it holds stays decrypted in memory between turns. Locking the app is not a feature yet;
//! if it becomes one, it must clear this cache.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use cortex_store::artifacts::ArtifactStore;
use cortex_store::file_cache::FileCache;

use crate::chat::decision_log;
use crate::chat::project_notebook::{
    stored::{self, Unread},
    NotebookText,
};
use crate::chat::retrieval::Corpus;

use crate::chat::store::{self, Instructions, Project};
use crate::chat::tools::ChatTool;
use crate::chat::{
    agents, calendar, canvas, computer, context, knowledge, libraries, local_models, memory,
    openapi, providers, script_tools, skills, tasks, vault, workbench,
};
use crate::tools::allowed_folder::AllowedFolder;

mod windows;

/// What the app's turns have read, kept in its `ChatState` (`part::<TurnStateCache>()`).
#[derive(Default)]
pub(crate) struct TurnStateCache {
    files: FileCache,
    /// Each model's context window, by reference. The built-in catalog never changes while the
    /// app runs, and looking up a reference it does not know (a gateway's, a local model's)
    /// costs milliseconds.
    windows: Mutex<HashMap<String, u64>>,
    /// The windows of the models on the person's own servers, as those servers said them.
    own_windows: windows::OwnWindows,
}

impl TurnStateCache {
    /// The state under the settings folder `config_dir`.
    pub(crate) fn at<'a>(&'a self, config_dir: &'a Path) -> TurnState<'a> {
        TurnState {
            cache: self,
            dir: config_dir,
        }
    }
}

/// A search index, with the value it was built from: an index is used only with that same value,
/// since its entries are positions in it.
pub(crate) struct Indexed<T, I = Corpus> {
    pub(crate) of: Arc<T>,
    pub(crate) index: Arc<I>,
}

impl<T, I> Indexed<T, I> {
    /// The index, when `value` is the one it was built from.
    pub(crate) fn for_value(&self, value: &Arc<T>) -> Option<Arc<I>> {
        Arc::ptr_eq(&self.of, value).then(|| self.index.clone())
    }
}

/// One settings folder's state, through the cache.
#[derive(Clone, Copy)]
pub(crate) struct TurnState<'a> {
    cache: &'a TurnStateCache,
    dir: &'a Path,
}

impl TurnState<'_> {
    /// The settings folder.
    pub(crate) fn dir(&self) -> &Path {
        self.dir
    }

    /// The context window of the model `reference` (see [`context::context_window`]).
    pub(crate) fn context_window(&self, reference: &str) -> u64 {
        // A built-in model's follows this computer's settings, which can change while it runs.
        if local_models::is_built_in(reference) {
            return context::context_window(reference);
        }
        // What the person's own server loaded counts, never what the model could take.
        if let Some(said) = self.own_window(reference) {
            return said;
        }
        let mut windows = self.cache.windows.lock().unwrap_or_else(|p| p.into_inner());
        *windows
            .entry(reference.to_string())
            .or_insert_with(|| context::context_window(reference))
    }

    /// Whether [`Self::context_window`] is the model's own size, and not the one assumed for a
    /// model nobody sizes.
    pub(crate) fn knows_window(&self, reference: &str) -> bool {
        local_models::is_built_in(reference)
            || self.own_window(reference).is_some()
            || providers::listed_window(reference).is_some()
    }

    /// The value `load` makes from this folder, reused while every file it read, and every
    /// folder in `folders` it lists, is unchanged.
    fn get<T: Send + Sync + 'static>(
        &self,
        name: &str,
        folders: &[PathBuf],
        load: impl FnOnce(&Path) -> T,
    ) -> Arc<T> {
        let key = format!("{name}@{}", self.dir.display());
        self.cache
            .files
            .get_or_load(&key, folders, || load(self.dir))
    }

    pub(crate) fn glossary(&self, id: &str, query: &str) -> Vec<String> {
        // A cached absence can skip the lookup. Only the live grant authorizes a read.
        if self.note_source(id).is_none() {
            return Vec::new();
        }
        crate::chat::grounding::project_rules::terms(self.dir, id, query)
    }

    pub(crate) fn projects(&self) -> Arc<Vec<Project>> {
        self.get("projects", &[], store::load_projects)
    }

    /// Cache only the offer. Execution rechecks the grant after approval.
    pub(crate) fn note_source(&self, project: &str) -> Option<String> {
        self.get(&format!("project-notes:{project}"), &[], |dir| {
            crate::chat::grounding::notes::grant(dir, project).map(|g| g.id)
        })
        .as_ref()
        .clone()
    }

    pub(crate) fn instructions(&self) -> Arc<Instructions> {
        self.get("instructions", &[], store::load_instructions)
    }

    pub(crate) fn ui_language(&self) -> Arc<String> {
        self.get("ui language", &[], crate::chat::ui_language::shown_code)
    }

    pub(crate) fn memories(&self) -> Arc<memory::Memories> {
        self.get("memories", &[], memory::load)
    }

    pub(crate) fn pages(&self) -> Arc<Vec<knowledge::Page>> {
        self.get("pages", &[], knowledge::load)
    }

    /// The knowledge pages' search index, rebuilt when the pages change.
    pub(crate) fn page_index(&self) -> Arc<Indexed<Vec<knowledge::Page>>> {
        self.get("page index", &[], |_| {
            let of = self.pages();
            let index = Arc::new(knowledge::index(&of));
            Indexed { of, index }
        })
    }

    /// The search index of the facts that apply to `project` and `agent`, rebuilt when the
    /// facts change.
    pub(in crate::chat) fn memory_index(
        &self,
        project: Option<&str>,
        agent: Option<&str>,
    ) -> Arc<Indexed<memory::Memories, memory::Index>> {
        let key = format!("memory index:{project:?}:{agent:?}");
        self.get(&key, &[], |_| {
            let of = self.memories();
            let index = Arc::new(memory::index(&of, project, agent));
            Indexed { of, index }
        })
    }

    /// The skills: a new or deleted skill folder, or a file added to one, changes the listing.
    pub(crate) fn skills(&self) -> Arc<Vec<skills::Skill>> {
        self.get("skills", &[skills::skills_dir(self.dir)], skills::list)
    }

    pub(crate) fn libraries(&self) -> Arc<Vec<libraries::Library>> {
        self.get("libraries", &[libraries::root(self.dir)], libraries::list)
    }

    pub(crate) fn vault(&self) -> Arc<Vec<vault::Secret>> {
        self.get("vault", &[], vault::list)
    }

    pub(crate) fn agents(&self) -> Arc<Vec<agents::Agent>> {
        self.get("agents", &[], agents::load)
    }

    /// Where the chat `id` works ([`store::load_workplace`]).
    pub(crate) fn workplace(&self, id: &str) -> Arc<Option<store::Workplace>> {
        self.get(&format!("workplace:{id}"), &[], |dir| {
            store::load_workplace(dir, id)
        })
    }

    pub(crate) fn notebook(&self, agent: &str) -> Arc<String> {
        self.get(&format!("notebook:{agent}"), &[], |dir| {
            agents::notebook(dir, agent)
        })
    }

    pub(crate) fn calendars(&self) -> Arc<calendar::Settings> {
        self.get("calendars", &[], calendar::load)
    }

    pub(crate) fn providers(&self) -> Arc<providers::ProvidersFile> {
        self.get("providers", &[], providers::load)
    }

    pub(crate) fn computer(&self) -> Arc<computer::ComputerSettings> {
        self.get("computer", &[], computer::load)
    }

    pub(crate) fn workbench_enabled(&self) -> bool {
        *self.get("workbench", &[], workbench::enabled)
    }

    /// "Send every tool with each request" (audit M4), off unless the person turned it on.
    pub(crate) fn send_all_tools(&self) -> bool {
        *self.get("send all tools", &[], crate::settings::send_all_tools)
    }

    /// "Widgets in answers" (change `answer-widgets-core`), on unless the person turned it off.
    pub(crate) fn answer_widgets(&self) -> bool {
        *self.get("answer widgets", &[], crate::settings::answer_widgets)
    }

    pub(crate) fn tasks(&self) -> Arc<Vec<tasks::Task>> {
        self.get("tasks", &[], tasks::load)
    }

    /// The folders approved for Code chats, as `load` (the host's) reads them from the profile's
    /// settings. The profile is the one local profile, chosen once at start; before it is chosen
    /// `load` reads nothing, and a value that read nothing is not kept.
    pub(crate) fn code_folders(
        &self,
        load: impl FnOnce() -> Vec<AllowedFolder>,
    ) -> Arc<Vec<AllowedFolder>> {
        self.get("code folders", &[], |_| load())
    }

    /// The tools of the user's enabled OpenAPI servers.
    pub(crate) fn openapi_tools(&self) -> Arc<Vec<ChatTool>> {
        self.get("openapi tools", &[], openapi::tools)
    }

    /// `feeds_read`, when the user subscribed to feeds.
    pub(crate) fn feed_tools(&self) -> Arc<Vec<ChatTool>> {
        self.get(
            "feed tools",
            &[tasks::feeds::feeds_path(self.dir)],
            tasks::feeds::definitions,
        )
    }

    /// The tools the assistant wrote that may be offered. Whether each is approved and signed
    /// by this app is checked again whenever any of their files changes, and every save, by
    /// this app or another, changes one.
    pub(crate) fn script_tools(&self) -> Arc<Vec<ChatTool>> {
        self.get(
            "script tools",
            &[script_tools::dir(self.dir)],
            script_tools::definitions,
        )
    }

    /// The canvases of `conversation`, oldest first. Each artifact's envelope is read once and
    /// kept by itself, so a canvas made in another chat costs one read of its manifest alone;
    /// the canvases of this chat are kept with the manifest and the blobs they were read from.
    /// Listing the artifact folders reads no file.
    pub(crate) fn canvases_for(&self, conversation: &str) -> Vec<canvas::Canvas> {
        let store = ArtifactStore::local(self.dir);
        let files = &self.cache.files;
        let canvases = store
            .manifests()
            .into_iter()
            .filter_map(|manifest| {
                let key = manifest.display().to_string();
                let envelope = files.get_or_load(&key, &[], || {
                    store
                        .envelope_at(&manifest)
                        .map_err(|e| log::warn!("not listed as an artifact: {e}"))
                        .ok()
                });
                let of_chat = envelope
                    .as_ref()
                    .as_ref()
                    .is_some_and(|e| canvas::of_chat(e, conversation));
                if !of_chat {
                    return None;
                }
                // The manifest is read again inside the load, so a save (which rewrites it)
                // makes the canvas stale even though its blobs never change.
                let canvas = files.get_or_load(&key, &[], || {
                    store
                        .envelope_at(&manifest)
                        .ok()
                        .and_then(|e| canvas::head_of(&store, &e))
                });
                canvas.as_ref().clone()
            })
            .collect();
        canvas::oldest_first(canvases)
    }

    /// The skills the model behind `gate` may read (R8.25, R5.10): one it may not is not even
    /// named to it. Classifications come from the cached envelopes, so an unchanged turn reads
    /// no manifest for them.
    pub(crate) fn skills_readable_by(
        &self,
        gate: &crate::chat::artifact_gate::Gate,
    ) -> Vec<skills::Skill> {
        let store = ArtifactStore::local(self.dir);
        let envelopes = self.envelopes(&store).into_iter().map(|(_, e)| e);
        let readable = crate::chat::skill_manifest::readable_by(
            crate::chat::skill_manifest::classes_of(envelopes),
            gate,
        );
        let mut list = (*self.skills()).clone();
        list.retain(|s| readable(&s.name));
        list
    }

    /// The title and classification of each artifact made in `conversation`, and the artifacts, made
    /// anywhere, whose manifest cannot be read.
    pub(crate) fn chat_classes(&self, conversation: &str) -> (Vec<Class>, Vec<Unread>) {
        let store = ArtifactStore::local(self.dir);
        let read = self.envelopes(&store);
        let of_chat = (read.iter())
            .filter(|(_, e)| canvas::of_chat(e, conversation))
            .map(|(_, e)| Class::of(e))
            .collect();
        let known: std::collections::HashSet<&Path> =
            read.iter().map(|(m, _)| m.as_path()).collect();
        // The cache may hold a failure that has passed, so what it does not know is read again.
        let unread = stored::unread(&store, |manifest| known.contains(manifest));
        (of_chat, unread)
    }

    /// Every artifact's envelope, each read once and kept by itself (the same entries
    /// [`Self::canvases_for`] keeps), with its manifest.
    fn envelopes(&self, store: &ArtifactStore) -> Vec<(PathBuf, cortex_artifacts::Envelope)> {
        store
            .manifests()
            .into_iter()
            .filter_map(|manifest| {
                let key = manifest.display().to_string();
                let envelope = self.cache.files.get_or_load(&key, &[], || {
                    store
                        .envelope_at(&manifest)
                        .map_err(|e| log::warn!("not listed as an artifact: {e}"))
                        .ok()
                });
                envelope.as_ref().clone().map(|e| (manifest, e))
            })
            .collect()
    }

    /// The notebook of `project` (R4.3), when it has one with text: found among the cached
    /// envelopes, and its head read again only when its manifest changed.
    pub(crate) fn project_notebook(&self, project: &str) -> Option<Arc<NotebookText>> {
        let store = ArtifactStore::local(self.dir);
        let found = self.envelopes(&store);
        let chosen = stored::pick(found.iter().map(|(_, e)| e.clone()), project)?;
        // External Markdown edits do not change the artifact manifest.
        if self.note_source(project).is_some() {
            let head = stored::head(&store, &chosen).ok()?;
            return stored::has_content(&head.markdown).then(|| Arc::new(head.text()));
        }
        let (manifest, _) = found.into_iter().find(|(_, e)| e.id == chosen.id)?;
        let key = manifest.display().to_string();
        let text = self.cache.files.get_or_load(&key, &[], || {
            // The manifest is read again inside the load, so a save makes the text stale.
            let envelope = store.envelope_at(&manifest).ok()?;
            let head = stored::head(&store, &envelope)
                .map_err(|e| log::warn!("the notebook of project {project} cannot be read: {e}"))
                .ok()?;
            stored::has_content(&head.markdown).then(|| head.text())
        });
        text.as_ref().clone().map(Arc::new)
    }

    /// The title and classification of `project`'s notebook and of its decision log (R5.10),
    /// from the cached envelopes; `None` for one it does not have. One that is there and cannot be
    /// read counts as confidential.
    pub(crate) fn project_classes(&self, project: &str) -> (Option<Class>, Option<Class>) {
        let store = ArtifactStore::local(self.dir);
        let read = self.envelopes(&store);
        let known: std::collections::HashSet<&Path> =
            read.iter().map(|(m, _)| m.as_path()).collect();
        let unread = stored::unread(&store, |manifest| known.contains(manifest));
        let found: Vec<_> = read.iter().map(|(_, e)| e.clone()).collect();
        let class = |e: cortex_artifacts::Envelope| Class::of(&e);
        let damaged = |kind, name: &str| {
            let one = unread.iter().find(|u| u.is(kind, project))?;
            Some(Class {
                id: one.id.clone(),
                title: name.to_string(),
                class: cortex_artifacts::Classification::Confidential,
            })
        };
        use cortex_artifacts::ArtifactType;
        (
            stored::pick(found.iter().cloned(), project)
                .map(class)
                .or_else(|| damaged(ArtifactType::ProjectNotebook, "Project notebook")),
            decision_log::stored::pick(found, project)
                .map(class)
                .map(|log| match self.project_decisions(project) {
                    Some(_) => log,
                    None => Class {
                        class: cortex_artifacts::Classification::Confidential,
                        ..log
                    },
                })
                .or_else(|| damaged(ArtifactType::Decision, "Project decisions")),
        )
    }

    /// The decision log of `project` (R4.4), when it has one: found among the cached envelopes,
    /// and its head read again only when its manifest changed.
    pub(crate) fn project_decisions(&self, project: &str) -> Option<Arc<decision_log::Log>> {
        let store = ArtifactStore::local(self.dir);
        let found = self.envelopes(&store);
        let chosen = decision_log::stored::pick(found.iter().map(|(_, e)| e.clone()), project)?;
        let (manifest, _) = found.into_iter().find(|(_, e)| e.id == chosen.id)?;
        let key = manifest.display().to_string();
        let log = self.cache.files.get_or_load(&key, &[], || {
            // The manifest is read again inside the load, so a save makes the log stale.
            let envelope = store.envelope_at(&manifest).ok()?;
            decision_log::stored::head(&store, &envelope)
                .map_err(|e| log::warn!("the decisions of project {project} cannot be read: {e}"))
                .ok()
        });
        log.as_ref().clone().map(Arc::new)
    }
}

/// An artifact's title and classification.
pub(crate) struct Class {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) class: cortex_artifacts::Classification,
}

impl Class {
    fn of(envelope: &cortex_artifacts::Envelope) -> Self {
        Class {
            id: envelope.id.to_string(),
            title: envelope.title.clone(),
            class: envelope.classification,
        }
    }
}

#[cfg(test)]
mod tests;
