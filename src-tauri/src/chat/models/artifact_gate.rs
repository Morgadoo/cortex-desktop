//! The one gate between artifacts and models (R5.10; report 09 §6.1, §6.6): an artifact's
//! `classification` decides which models may read its content. `public` and `internal` content
//! may go to any model; `confidential` and `restricted` content only to a model on this
//! computer.
//!
//! A [`Gate`] is built for the model that will read, with the same test of "on this computer"
//! that R5.8's Privado rule and routing use (`profiles::runs_here`), and every path that turns
//! artifact content into model input puts it through [`Gate::pass`] (or [`Gate::chat`] for a
//! chat that already read confidential content). The paths say what they have; only this module
//! decides. What it keeps back is named in one sentence, and what it lets through to a model here
//! is remembered, so the turn can mark its chat confidential. So is what it lets through of other
//! chats, so that what they read from outside counts for this one.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use cortex_artifacts::Classification;
use cortex_store::references::References;

use crate::chat::references;
use crate::support::error::StoreError;

/// Who reads the content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reader {
    /// A model on this computer: the built-in runtime or a local server.
    Here,
    /// Anything else, including a reference not yet resolved to a model.
    Cloud,
}

/// Content the gate's reader was given, by what says its classification now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Given {
    Artifact(String),
    Library(String),
    Chat(String),
    /// A text, by a reading of what it and its chat refer to.
    Text(Ask),
}

/// Says whether something stays on this computer now.
#[derive(Clone)]
pub(crate) struct Ask(std::sync::Arc<dyn Fn() -> bool + Send + Sync>);

impl Ask {
    pub(crate) fn new(stays: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Ask(std::sync::Arc::new(stays))
    }

    pub(crate) fn stays(&self) -> bool {
        (self.0)()
    }

    /// Asks, when called, whether it may leave.
    pub(crate) fn open(&self) -> impl Fn() -> bool + Send + Sync + 'static {
        let ask = self.clone();
        move || !ask.stays()
    }
}

impl std::fmt::Debug for Ask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Ask")
    }
}

impl PartialEq for Ask {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Ask {}

impl Given {
    /// Whether it stays on this computer now. What is gone keeps nothing here.
    fn stays(&self, config_dir: &Path) -> bool {
        match self {
            Given::Text(ask) => ask.stays(),
            Given::Artifact(id) => id.parse().is_ok_and(|id| {
                match cortex_store::artifacts::ArtifactStore::local(config_dir).load(&id) {
                    Ok(envelope) => envelope.classification.stays_here(),
                    Err(e) => !matches!(e, StoreError::NotFound { .. }),
                }
            }),
            Given::Library(id) => match crate::chat::libraries::find(config_dir, id) {
                Ok(library) => library.is_some_and(|l| l.classification.stays_here()),
                Err(_) => true,
            },
            Given::Chat(id) => references::saved_chat_stays(config_dir, id),
        }
    }
}

/// What a turn's gates gave, also after a backup model took over: asked again before each request.
#[derive(Debug, Clone, Default)]
pub(crate) struct GivenSoFar(std::sync::Arc<Mutex<Vec<Given>>>);

impl GivenSoFar {
    pub(crate) fn of(given: impl IntoIterator<Item = Given>) -> Self {
        GivenSoFar(std::sync::Arc::new(Mutex::new(given.into_iter().collect())))
    }

    fn list(&self) -> Vec<Given> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Adds what was asked, beside what the gate gave.
    pub(crate) fn also(&self, stays: Ask) {
        let mut given = self.0.lock().unwrap_or_else(|e| e.into_inner());
        given.push(Given::Text(stays));
    }

    /// Asks, when called, whether what was given by then may still leave.
    pub(crate) fn open(&self, config_dir: &Path) -> impl Fn() -> bool + Send + Sync + 'static {
        let (given, dir) = (self.clone(), config_dir.to_path_buf());
        move || given.may_leave(&dir)
    }

    /// Whether none of it stays on this computer now.
    pub(crate) fn may_leave(&self, config_dir: &Path) -> bool {
        !self.list().iter().any(|one| one.stays(config_dir))
    }
}

/// What the text a turn starts from was made from, by the turn's chat, and what that turn is given:
/// kept for as long as whoever started the turn holds it.
#[derive(Debug, Default)]
pub(crate) struct Handed(Mutex<HashMap<String, Weak<Mutex<Vec<Given>>>>>);

impl Handed {
    /// The next turns of `chat` start from a text made from what `from` holds now.
    pub(crate) fn to(&self, chat: &str, from: &GivenSoFar) -> GivenSoFar {
        let given = GivenSoFar::of(from.list());
        let mut chats = self.0.lock().unwrap_or_else(|e| e.into_inner());
        chats.retain(|_, one| one.strong_count() > 0);
        chats.insert(chat.to_string(), Arc::downgrade(&given.0));
        given
    }

    /// What a turn of `chat` adds to.
    pub(crate) fn of(&self, chat: &str) -> GivenSoFar {
        let chats = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let handed = chats.get(chat).and_then(Weak::upgrade);
        handed.map(GivenSoFar).unwrap_or_default()
    }
}

/// The gate for one reader. Shared by everything one turn (or one call) sends.
#[derive(Debug)]
pub(crate) struct Gate {
    reader: Reader,
    withheld: Mutex<Vec<String>>,
    /// How many of `withheld` [`Self::news`] already said.
    said: Mutex<usize>,
    /// Why notes were kept back that nothing says are confidential, and whether [`Self::news`] said it.
    unread: OnceLock<String>,
    unread_said: OnceLock<()>,
    read_confidential: Arc<AtomicBool>,
    /// What the chat holds or refers to is confidential, or cannot be read.
    question_stays: Arc<AtomicBool>,
    /// The ids of the artifacts let through, for the activity log's record of what left
    /// (R6.11).
    passed: Mutex<Vec<String>>,
    /// What was let through of other chats, each by its id and a hash of the text, until the turn
    /// counts it ([`Self::take_from_chats`]).
    from_chats: Mutex<Vec<(String, String)>>,
    given: GivenSoFar,
    /// What was given since [`Self::newly_given`].
    new: Mutex<Vec<Given>>,
}

impl Gate {
    pub(crate) fn new(reader: Reader) -> Self {
        Gate {
            reader,
            withheld: Mutex::new(Vec::new()),
            said: Mutex::new(0),
            unread: OnceLock::new(),
            unread_said: OnceLock::new(),
            read_confidential: Arc::default(),
            question_stays: Arc::default(),
            passed: Mutex::new(Vec::new()),
            from_chats: Mutex::default(),
            given: GivenSoFar::default(),
            new: Mutex::default(),
        }
    }

    /// The gate for the model `reference` (`vendor/model`). A profile or Automático that is not
    /// resolved yet counts as the cloud: it may become one.
    pub(crate) fn for_model(config_dir: &Path, reference: &str) -> Self {
        Gate::new(reader_of(config_dir, reference))
    }

    /// The gate for a turn on `reference` in `chat`. A chat that already read
    /// confidential content goes to no model elsewhere, whatever answers in its place: refused.
    pub(crate) fn for_turn(
        config_dir: &Path,
        reference: &str,
        chat: &crate::chat::store::Conversation,
    ) -> Result<Self, crate::chat::error::ChatError> {
        let gate = Gate::for_model(config_dir, reference);
        if !gate.chat(&chat.title, chat.confidential) {
            return Err(crate::chat::error::ChatError::Invalid(STOPPED.into()));
        }
        Ok(gate)
    }

    /// Whether content of `classification` may reach this reader (the table of design D1).
    pub(crate) fn admits(&self, classification: Classification) -> bool {
        self.reader == Reader::Here || !classification.stays_here()
    }

    /// `content` of the artifact titled `title` when this reader may read it, else `None`, with
    /// the title kept for [`Self::sentence`].
    pub(crate) fn pass<T>(
        &self,
        title: &str,
        classification: Classification,
        content: T,
    ) -> Option<T> {
        if !self.admits(classification) {
            self.withhold(title);
            return None;
        }
        if classification.stays_here() {
            self.read_confidential.store(true, Ordering::Relaxed);
        }
        Some(content)
    }

    /// [`Self::pass`] for artifact `id`, remembered when let through: the activity log names
    /// it among what a request carried ([`Self::sent`]).
    pub(crate) fn pass_artifact<T>(
        &self,
        id: &str,
        title: &str,
        classification: Classification,
        content: T,
    ) -> Option<T> {
        let passed = self.pass(title, classification, content)?;
        let mut ids = self.passed.lock().unwrap_or_else(|e| e.into_inner());
        if !ids.iter().any(|i| i == id) {
            ids.push(id.to_string());
        }
        self.gave(Given::Artifact(id.to_string()));
        Some(passed)
    }

    /// Remembers that the reader was given `content`, which may become confidential before the next
    /// request that carries it.
    pub(crate) fn gave(&self, content: Given) {
        let mut new = self.new.lock().unwrap_or_else(|e| e.into_inner());
        new.push(content.clone());
        let mut given = self.given.0.lock().unwrap_or_else(|e| e.into_inner());
        if !given.contains(&content) {
            given.push(content);
        }
    }

    /// [`Self::gave`] for all that `other` holds.
    pub(crate) fn took(&self, other: &GivenSoFar) {
        other.list().into_iter().for_each(|one| self.gave(one));
    }

    /// Adds to `read`, by id, what was given since the last call.
    pub(crate) fn newly_given(&self, read: &mut References) {
        for one in self.new.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
            match one {
                Given::Artifact(id) => read.artifacts.insert(id),
                Given::Library(id) => read.libraries.insert(id),
                Given::Chat(id) => read.chats.insert(id),
                Given::Text(_) => false,
            };
        }
    }

    pub(crate) fn given(&self) -> GivenSoFar {
        self.given.clone()
    }

    /// Adds to `given`, which is asked with what this gate gives.
    pub(crate) fn adding_to(mut self, given: GivenSoFar) -> Self {
        self.given = given;
        self
    }

    /// Whether what the reader was given stays on this computer now, for a text it wrote.
    pub(crate) fn stays(&self, config_dir: &Path) -> bool {
        self.read_confidential() || !self.given.may_leave(config_dir)
    }

    /// The ids of the artifacts let through so far.
    pub(crate) fn sent(&self) -> Vec<String> {
        self.passed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Whether a chat may be read: one marked confidential (it already read confidential content
    /// on a model here) only by a model here.
    pub(crate) fn chat(&self, title: &str, confidential: bool) -> bool {
        let class = if confidential {
            Classification::Confidential
        } else {
            Classification::Internal
        };
        self.pass(title, class, ()).is_some()
    }

    /// `text` of the chat `id`, or made from it, goes to the reader: what that chat had read from
    /// outside may be in it.
    pub(crate) fn note_chat(&self, id: &str, text: &str) {
        use sha2::{Digest, Sha256};
        let hash = format!("{:x}", Sha256::digest(format!("{id}\n{text}").as_bytes()));
        let mut from = self.from_chats.lock().unwrap_or_else(|e| e.into_inner());
        from.push((id.to_string(), hash[..16].to_string()));
    }

    /// What was let through of other chats since the last call.
    pub(crate) fn take_from_chats(&self) -> Vec<(String, String)> {
        std::mem::take(&mut *self.from_chats.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// [`Self::chat`] for the chat `id` as it is saved, read as a source: by its flag and by what it
    /// refers to. Remembered when let through.
    pub(crate) fn source_chat(&self, config_dir: &Path, id: &str, title: &str) -> bool {
        let read = self.chat(title, references::saved_chat_stays(config_dir, id));
        if read {
            self.gave(Given::Chat(id.to_string()));
        }
        read
    }

    fn withhold(&self, title: &str) {
        let mut withheld = self.withheld.lock().unwrap_or_else(|e| e.into_inner());
        let title = if title.trim().is_empty() {
            "Untitled".to_string()
        } else {
            title.trim().to_string()
        };
        if !withheld.contains(&title) {
            withheld.push(title);
        }
    }

    /// Whether confidential content went through to this (local) reader.
    pub(crate) fn read_confidential(&self) -> bool {
        self.read_confidential.load(Ordering::Relaxed)
    }

    /// Keeps what the chat asks from the services elsewhere that a search uses. For a reader here,
    /// which the turn was kept on, the chat counts as one that read confidential content.
    pub(crate) fn keep_question(&self) {
        self.question_stays.store(true, Ordering::Relaxed);
        if self.reader == Reader::Here {
            self.read_confidential.store(true, Ordering::Relaxed);
        }
    }

    /// Whether what is searched for goes to no embedding or reranking service elsewhere.
    pub(crate) fn keeps_question(&self) -> bool {
        self.question_stays.load(Ordering::Relaxed) || self.read_confidential()
    }

    /// [`Self::keeps_question`], to be asked again right before the question is sent.
    pub(crate) fn question(&self) -> Ask {
        let either = [self.question_stays.clone(), self.read_confidential.clone()];
        Ask::new(move || either.iter().any(|stays| stays.load(Ordering::Relaxed)))
    }

    /// What was kept back, by title.
    pub(crate) fn withheld(&self) -> Vec<String> {
        self.withheld
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Notes were kept back because something cannot be read: `why` is said to the model and the person.
    pub(crate) fn cannot_read(&self, why: &str) {
        self.unread.get_or_init(|| why.to_string());
    }

    pub(crate) fn unread(&self) -> Option<&str> {
        self.unread.get().map(String::as_str)
    }

    /// What was left out and why, or `None` when nothing was.
    pub(crate) fn sentence(&self) -> Option<String> {
        let all = left_out(&self.withheld()).into_iter();
        let all: Vec<_> = all.chain(self.unread().map(str::to_string)).collect();
        (!all.is_empty()).then(|| all.join(" "))
    }

    /// The sentences for what was kept back since the last call, so a turn says each once.
    pub(crate) fn news(&self) -> Vec<String> {
        let withheld = self.withheld();
        let mut said = self.said.lock().unwrap_or_else(|e| e.into_inner());
        let new = left_out(withheld.get(*said..).unwrap_or_default());
        *said = withheld.len();
        let unread = self.unread.get().cloned();
        let unread = unread.filter(|_| self.unread_said.set(()).is_ok());
        new.into_iter().chain(unread).collect()
    }

    /// Whether a fallback model may take over this reader's request: after confidential content
    /// went to a model here, only another model here.
    pub(crate) fn fallback_allowed(&self, config_dir: &Path, reference: &str) -> bool {
        !self.read_confidential() || reader_of(config_dir, reference) == Reader::Here
    }

    /// Later tool reads must use the actual recipient after an allowed fallback.
    /// Keep the gate (including its confidential flag) for a same-class switch.
    pub(crate) fn switch_reader(
        self: &mut std::sync::Arc<Self>,
        config_dir: &Path,
        reference: &str,
    ) {
        let reader = reader_of(config_dir, reference);
        if self.reader != reader {
            let mut next = Self::new(reader);
            next.given = self.given.clone();
            if self.question_stays.load(Ordering::Relaxed) {
                next.keep_question();
            }
            *self = std::sync::Arc::new(next);
        }
    }
}

/// Whether text a chat's model wrote may be handed on to the model `reference` in a new chat:
/// after the chat read confidential content (`stay_here`), only to a model here, and the new chat
/// is confidential too (the answer). Refused otherwise.
pub(crate) fn carries(
    config_dir: &Path,
    reference: &str,
    stay_here: bool,
) -> Result<bool, crate::chat::error::ChatError> {
    if stay_here && reader_of(config_dir, reference) != Reader::Here {
        return Err(crate::chat::error::ChatError::Invalid(CHAT_STAYS.into()));
    }
    Ok(stay_here)
}

/// The model that may read content of `class` for an errand outside a turn: `reference` when
/// the gate lets it, else the model on this computer nearest to `profile`, searched over R5.8's
/// rungs; `None` when there is none, and then nothing is sent.
pub(crate) async fn model_for(
    config_dir: &Path,
    reference: Option<String>,
    class: Classification,
    profile: crate::chat::profiles::Profile,
) -> Option<String> {
    let rungs = crate::chat::decisor::routing::AppRungs::new(config_dir);
    model_on(&rungs, reference, class, profile).await
}

/// [`model_for`] over the given rungs (the app's, or a test's).
pub(crate) async fn model_on(
    rungs: &dyn crate::chat::decisor::routing::Rungs,
    reference: Option<String>,
    class: Classification,
    profile: crate::chat::profiles::Profile,
) -> Option<String> {
    if let Some(r) = reference.filter(|r| !class.stays_here() || rungs.runs_here(r)) {
        return Some(r);
    }
    crate::chat::decisor::routing::stay_here(rungs, profile)
        .await
        .map(|(_, model)| model)
}

/// The model and its gate for an errand on the text of artifact `artifact_id` ("Improve with
/// AI") or on one that `stays` here for what it refers to or the chat it is written in, asked for
/// on `reference`: that model when it may read the text, else the nearest model here; an error with
/// the one sentence when there is none.
pub(crate) async fn for_errand(
    config_dir: &Path,
    reference: &str,
    artifact_id: Option<String>,
    stays: Ask,
) -> Result<(String, Gate), crate::chat::error::ChatError> {
    let concrete = crate::chat::connect::concrete(config_dir, reference).await?;
    let named = artifact_id.clone();
    let (title, class) = match artifact_id.and_then(|id| id.parse().ok()) {
        Some(id) => match cortex_store::artifacts::ArtifactStore::local(config_dir).load(&id) {
            Ok(envelope) => (envelope.title, envelope.classification),
            Err(StoreError::NotFound { .. }) => Default::default(),
            // It is there, and what it is cannot be read.
            Err(_) => (id.to_string(), Classification::Confidential),
        },
        None => Default::default(),
    };
    let class = match stays.stays() && !class.stays_here() {
        true => Classification::Confidential,
        false => class,
    };
    let fast = crate::chat::profiles::Profile::Fast;
    let model = model_for(config_dir, Some(concrete), class, fast).await;
    let gate = Gate::for_model(config_dir, model.as_deref().unwrap_or_default());
    gate.gave(Given::Text(stays));
    if let Some(id) = named {
        gate.gave(Given::Artifact(id));
    }
    match (gate.pass(&title, class, ()), model) {
        (Some(()), Some(model)) => Ok((model, gate)),
        _ if title.is_empty() => Err(crate::chat::error::ChatError::Invalid(CHAT_STAYS.into())),
        _ => Err(crate::chat::error::ChatError::Invalid(
            gate.sentence()
                .unwrap_or_else(|| crate::chat::profiles::NO_LOCAL.into()),
        )),
    }
}

/// The model and gate for an errand on a chat's text (its title, follow-ups, a translation, a
/// reflection) asked for on `reference`: refused when the chat read confidential content and
/// the model is not on this computer. The gate then keeps a cloud backup model out too.
pub(crate) async fn for_chat(
    config_dir: &Path,
    reference: &str,
    title: &str,
    stays: Ask,
) -> Result<(String, Gate), crate::chat::error::ChatError> {
    let concrete = crate::chat::connect::concrete(config_dir, reference).await?;
    let gate = Gate::for_model(config_dir, &concrete);
    if gate.chat(title, stays.stays()) {
        gate.gave(Given::Text(stays));
        Ok((concrete, gate))
    } else {
        Err(crate::chat::error::ChatError::Invalid(CHAT_STAYS.into()))
    }
}

/// Where `reference` runs, with the settings in `config_dir`.
pub(crate) fn reader_of(config_dir: &Path, reference: &str) -> Reader {
    let file = crate::chat::providers::load(config_dir);
    if crate::chat::profiles::runs_here(&file, reference) {
        Reader::Here
    } else {
        Reader::Cloud
    }
}

/// The sentence for what a cloud model was not given. The titles are joined, quoted, in one
/// sentence; the window translates it by its pattern (`chat/notices.ts`).
pub(crate) fn left_out(titles: &[String]) -> Option<String> {
    match titles {
        [] => None,
        [one] => Some(format!(
            "Left out: \u{201c}{one}\u{201d} is confidential and stays on this computer, and there is no model here to read it."
        )),
        many => Some(format!(
            "Left out: {} are confidential and stay on this computer, and there is no model here to read them.",
            many.iter()
                .map(|t| format!("\u{201c}{t}\u{201d}"))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// Said to the model when, after a confidential read, it tries to save something other chats
/// read or to search the web.
pub(crate) const KEPT_IN: &str = "This chat read a confidential artifact: nothing from it is saved where other chats read it, and nothing is sent to a web search. Answer from what you have.";

/// Said when an errand would send a confidential chat's text to a model elsewhere.
pub(crate) const CHAT_STAYS: &str = "Not sent: this chat read a confidential artifact, which stays on this computer, and that model is not on this computer.";

/// Said when a chat whose history holds confidential content would go to a cloud model and
/// there is no model here.
pub(crate) const STOPPED: &str = "Not sent: this chat or message refers to something confidential, or to something that cannot be read, so it stays on this computer, but there is no model here to answer it. Set one up under Settings → Model, or start a new chat without it.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table() {
        let here = Gate::new(Reader::Here);
        let cloud = Gate::new(Reader::Cloud);
        for c in [Classification::Public, Classification::Internal] {
            assert!(here.admits(c) && cloud.admits(c), "{c:?}");
        }
        for c in [Classification::Confidential, Classification::Restricted] {
            assert!(here.admits(c), "{c:?} here");
            assert!(!cloud.admits(c), "{c:?} in the cloud");
        }
    }

    #[test]
    fn pass_keeps_back_and_names_what_it_kept() {
        let cloud = Gate::new(Reader::Cloud);
        assert_eq!(cloud.pass("Plan", Classification::Internal, 1), Some(1));
        assert_eq!(
            cloud.pass("Salaries", Classification::Confidential, 2),
            None
        );
        assert_eq!(cloud.pass("Salaries", Classification::Restricted, 3), None);
        assert_eq!(cloud.withheld(), ["Salaries"]);
        assert!(cloud
            .sentence()
            .unwrap()
            .contains("\u{201c}Salaries\u{201d}"));
        assert!(!cloud.read_confidential());
    }

    #[test]
    fn a_local_reader_reads_and_is_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let here = Gate::new(Reader::Here);
        assert_eq!(
            here.pass("Salaries", Classification::Confidential, 2),
            Some(2)
        );
        assert!(here.read_confidential());
        assert!(here.sentence().is_none());
        assert!(!here.fallback_allowed(dir.path(), "anthropic/claude-haiku-5-5"));
        assert!(here.fallback_allowed(dir.path(), "local/qwen3.5-0.8b"));
    }

    #[test]
    fn a_confidential_chat_is_read_only_here() {
        assert!(!Gate::new(Reader::Cloud).chat("Budget chat", true));
        assert!(Gate::new(Reader::Cloud).chat("Other chat", false));
        assert!(Gate::new(Reader::Here).chat("Budget chat", true));
    }

    #[test]
    fn unresolved_references_count_as_the_cloud() {
        let dir = tempfile::tempdir().unwrap();
        let of = |reference| reader_of(dir.path(), reference);
        assert_eq!(of("profile/fast"), Reader::Cloud);
        assert_eq!(of("auto/router"), Reader::Cloud);
        assert_eq!(of("anthropic/claude-haiku-5-5"), Reader::Cloud);
        assert_eq!(of("local/qwen3.5-0.8b"), Reader::Here);
    }

    #[test]
    fn several_titles_make_one_sentence() {
        let s = left_out(&["A".into(), "B".into()]).unwrap();
        assert_eq!(s.matches('.').count(), 1, "{s}");
    }
}
