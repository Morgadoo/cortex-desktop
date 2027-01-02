//! A project's notebook consolidated in the background after its chats' cards change
//! ([`crate::chat::project_notebook`], design D4 of `project-notebook`): once per quiet period,
//! one consolidation at a time, by a model the user set up or by the extract, and never in a
//! turn's way. "Update now" runs the same consolidation at once over every shared card. When a
//! chat stops sharing or a decision is withdrawn, a retraction runs at once: it drops the
//! sections built only from chats that no longer share, and consolidates again without what was
//! retracted (R4.4, design D4 of `decision-log`).

use std::collections::HashMap;
use std::time::Duration;

use chrono::{DateTime, Utc};

use super::*;
use crate::chat::artifact_gate::{Given, GivenSoFar};
use crate::chat::artifacts::ArtifactStore;
use crate::chat::decision_log::{self, retraction::Retracted};
use crate::chat::kept_here::{self, Chats};
use crate::chat::profiles::{self, Profile};
use crate::chat::project_notebook::{self, stored, WrittenBy};
use crate::chat::store::{ChatCard, ConversationSummary, ShareMode};

/// How long a project's cards must stay unchanged before its notebook is consolidated: a burst
/// of turns costs one consolidation.
const QUIET: Duration = Duration::from_secs(30);
/// How long the model may take before the extract writes the notebook instead.
const NOTEBOOK_SECS: u64 = 90;
/// Tokens of the model's reply: a dozen sections, with room for a model that thinks first.
const REPLY_TOKENS: u64 = 4_000;

/// The app's notebook jobs, in its `ChatState` (`part::<NotebookJobs>()`).
#[derive(Default)]
pub(crate) struct NotebookJobs {
    /// Project id → the latest scheduled consolidation; an earlier one that wakes up gives way.
    tickets: std::sync::Mutex<HashMap<String, u64>>,
    /// Project id → when this app last consolidated it, also when nothing changed, so the same
    /// cards are not sent again. The notebook's record keeps it across restarts.
    last: std::sync::Mutex<HashMap<String, DateTime<Utc>>>,
    /// One consolidation at a time, so two never write the same notebook at once.
    writing: tokio::sync::Mutex<()>,
}

fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|p| p.into_inner())
}

/// Which cards a consolidation folds in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The cards updated since the last consolidation: after a turn.
    Changed,
    /// Every shared card: "Update now".
    All,
    /// Every shared card, after dropping what came only from chats that no longer share: a
    /// chat's sharing was turned off or a decision withdrawn.
    Retract,
}

/// Starts a [`Mode::Retract`] run for `project` in the background, at once.
pub(crate) fn retract_soon(host: Arc<dyn Host>, project: String) {
    tauri::async_runtime::spawn(async move {
        if let Err(e) = run(host.as_ref(), &project, Mode::Retract, None).await {
            warn!("could not retract from the notebook of project {project}: {e}");
        }
    });
}

/// What `project` no longer gives its chats, from the index and its decision log; `except` (the
/// asking chat, which may have changed since) is not read.
pub(crate) fn retracted(
    dir: &std::path::Path,
    project: &str,
    except: &str,
    log: Option<&decision_log::Log>,
) -> Retracted {
    Retracted::of(
        cortex_store::index::project_unshared(dir, project, except),
        log,
    )
}

/// Consolidates `project`'s notebook after [`QUIET`], unless another card of the project changes
/// meanwhile, which starts the wait again. `trigger` is the chat whose card changed.
pub(super) fn schedule(host: Arc<dyn Host>, project: String, trigger: String) {
    schedule_after(host, project, trigger, QUIET);
}

pub(super) fn schedule_after(
    host: Arc<dyn Host>,
    project: String,
    trigger: String,
    quiet: Duration,
) {
    let jobs = host.chat_state().part::<NotebookJobs>();
    let ticket = {
        let mut tickets = lock(&jobs.tickets);
        let n = tickets.entry(project.clone()).or_default();
        *n += 1;
        *n
    };
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(quiet).await;
        if lock(&jobs.tickets).get(&project) != Some(&ticket) {
            return;
        }
        if let Err(e) = run(host.as_ref(), &project, Mode::Changed, Some(&trigger)).await {
            warn!("could not update the notebook of project {project}: {e}");
        }
    });
}

/// The model that writes the notebook, from the models of the chats whose cards are folded in:
/// one of those when it runs on this computer, so a chat kept local stays local; else Rápido
/// (local too when Privado is on). `None` when neither resolves: nothing is sent and the
/// extract writes it.
pub(super) async fn notebook_model(
    config_dir: &std::path::Path,
    chat_models: Vec<String>,
) -> Option<String> {
    let file = providers::load(config_dir);
    if let Some(local) = chat_models
        .into_iter()
        .find(|m| profiles::runs_here(&file, m))
    {
        return Some(local);
    }
    profiles::resolve(config_dir, Profile::Fast).await.ok()
}

/// The model that consolidates the notebook, given the one picked: the notebook is an artifact,
/// and a confidential one is consolidated only on a model here (R5.10), else by the extract.
pub(super) async fn notebook_reader(
    dir: &std::path::Path,
    project_id: &str,
    picked: String,
) -> Option<String> {
    let store = ArtifactStore::local(dir);
    // The decisions that were withdrawn are named to it too.
    let class = |found: Result<Option<cortex_artifacts::Envelope>, ChatError>| match found {
        Ok(found) => found.map(|one| one.classification).unwrap_or_default(),
        Err(_) => cortex_artifacts::Classification::Confidential,
    };
    let notebook = class(stored::load(&store, project_id).map(|n| n.map(|n| n.envelope)));
    let class = match notebook.stays_here() {
        true => notebook,
        false => class(
            decision_log::stored::load(&store, project_id)
                .and_then(|_| decision_log::stored::find(&store, project_id)),
        ),
    };
    crate::chat::artifact_gate::model_for(dir, Some(picked), class, Profile::Fast).await
}

/// What the project gives a chat's prompt besides its instructions (its active decisions, the
/// notebook and the other chats' cards without what was retracted, within one budget), and the
/// record of it for the chat's "Using:" line. The decisions and the notebook come through the
/// turn's state cache and the cards from the conversation index, so no sibling's file is opened.
pub(crate) fn project_context(
    state: &TurnState,
    project: &Project,
    id: &str,
    model: &str,
    gate: &crate::chat::artifact_gate::Gate,
) -> crate::chat::project_notebook::ProjectContext {
    // Each is an artifact with its own classification (R5.10).
    let (notebook_class, decisions_class) = state.project_classes(&project.id);
    let mut notebook = state.project_notebook(&project.id);
    let mut decisions = state.project_decisions(&project.id);
    // One that cannot be loaded was not read by a model here.
    let notebook_class = notebook_class.filter(|c| notebook.is_some() || !gate.admits(c.class));
    let decisions_class = decisions_class.filter(|c| decisions.is_some() || !gate.admits(c.class));
    // One that cannot be read gives nothing to anyone; a model elsewhere is told it was left out.
    let readable = |found: Option<crate::chat::turn::state_cache::Class>| {
        found.is_none_or(|one| {
            gate.pass_artifact(&one.id, &one.title, one.class, ())
                .is_some()
        })
    };
    let (notebook_may, decisions_may) = (readable(notebook_class), readable(decisions_class));
    notebook = notebook.filter(|_| notebook_may);
    decisions = decisions.filter(|_| decisions_may);
    // What a chat keeps here comes along only in a chat that does so too: it would mark every other.
    let (along, chats) = (gate.read_confidential(), Chats::now(state.dir()));
    let here = gate.admits(cortex_artifacts::Classification::Confidential);
    let (mut hidden, apart) = Retracted::open(
        cortex_store::index::project_unshared(state.dir(), &project.id, id),
        decisions.as_mut().map(Arc::make_mut),
        notebook.as_mut().map(Arc::make_mut),
        (!along).then_some(&chats),
    );
    let rows = if project.share_mode == store::ShareMode::Cards {
        cortex_store::index::project_cards(state.dir(), &project.id, id)
    } else {
        Vec::new()
    };
    hidden.filter_sources(
        project.share_mode,
        decisions.as_mut().map(Arc::make_mut),
        notebook.as_mut().map(Arc::make_mut),
        &rows,
    );
    let mut rows = hidden.cards(rows);
    rows.retain(|(chat, _)| along || !here || !chats.stay([chat.id.as_str()]));
    rows.retain(|(chat, _)| gate.source_chat(state.dir(), &chat.id, &chat.title));
    let from = sources(decisions.as_deref(), notebook.as_deref());
    gate.gave(Given::Text(kept_here::asking(state.dir(), from)));
    let mut context = crate::chat::project_notebook::project_context(
        project,
        decisions.as_deref(),
        notebook.as_deref(),
        &rows,
        model.starts_with("local/"),
    );
    for (summary, card) in &rows {
        if context.used.chats.iter().any(|chat| chat.id == summary.id) {
            let said = crate::chat::chat_cards::said(card);
            gate.note_chat(&summary.id, &format!("{}\n{said}", summary.title));
        }
    }
    context.apart = if here { apart } else { 0 };
    let shown = context.notebook.as_deref().unwrap_or_default();
    let sections = notebook.iter().flat_map(|n| n.written_from());
    for (section, chat) in sections.filter(|(section, _)| shown.contains(&section.body)) {
        gate.note_chat(&chat, &format!("{}\n{}", section.heading, section.body));
    }
    context
}

/// The chats that the decisions and the sections came from.
fn sources<'a>(
    log: Option<&'a decision_log::Log>,
    notebook: Option<&'a project_notebook::NotebookText>,
) -> impl Iterator<Item = String> + 'a {
    let decisions = log.into_iter().flat_map(|log| &log.decisions);
    let decided = decisions.filter_map(|d| Some(d.chat()?.to_string()));
    let sections = notebook.into_iter().flat_map(|n| {
        let notebook = project_notebook::Notebook::parse(&n.markdown);
        Vec::from_iter(notebook.parts().flat_map(|(h, _)| n.record.chats(h)))
    });
    decided.chain(sections)
}

/// Consolidates `project_id`'s notebook from its shared cards (`mode` says which) and returns
/// its head afterwards, `None` when the project still has no notebook.
pub(crate) async fn run(
    host: &dyn Host,
    project_id: &str,
    mode: Mode,
    trigger: Option<&str>,
) -> Result<Option<stored::Head>, ChatError> {
    let dir = host.config_dir()?;
    let choose = |models: Vec<String>| async {
        let picked = notebook_model(&dir, models).await?;
        notebook_reader(&dir, project_id, picked).await
    };
    run_with(host, &dir, project_id, mode, trigger, choose).await
}

/// [`run`] with the choice of model given the folded chats' models, so tests name their fake one.
pub(super) async fn run_with<F, Fut>(
    host: &dyn Host,
    dir: &std::path::Path,
    project_id: &str,
    mode: Mode,
    trigger: Option<&str>,
    choose: F,
) -> Result<Option<stored::Head>, ChatError>
where
    F: FnOnce(Vec<String>) -> Fut,
    Fut: std::future::Future<Output = Option<String>>,
{
    let jobs = host.chat_state().part::<NotebookJobs>();
    let _one = jobs.writing.lock().await;
    let project = store::load_projects(dir)
        .into_iter()
        .find(|p| p.id == project_id)
        .ok_or_else(|| ChatError::Invalid("There is no such project.".into()))?;
    let artifacts = ArtifactStore::local(dir);
    let mut log = decision_log::stored::load(&artifacts, project_id)?;
    let whole_log = log.clone();
    let mut retracted = retracted(dir, project_id, "", Some(&log));
    let all_rows = cortex_store::index::project_cards(dir, project_id, "");
    let mut head = stored::load(&artifacts, project_id)?;
    if !retracted.is_empty() {
        retracted.filter_sources(
            project.share_mode,
            Some(&mut log),
            head.as_ref().map(stored::Head::text).as_mut(),
            &all_rows,
        );
    }
    // A retraction also rewrites the sections of the chats whose cards lost lines; any other run
    // drops only what came from chats that no longer share.
    let tainted = if mode == Mode::Retract {
        retracted.tainted(&all_rows)
    } else {
        Vec::new()
    };
    let dropped = drop_retracted(
        host,
        &artifacts,
        &project,
        head.as_ref(),
        &retracted,
        &tainted,
    )?;
    if let Some(saved) = dropped {
        head = Some(saved);
    }
    // A project that does not share its chats gives the notebook nothing.
    if project.share_mode != ShareMode::Cards {
        return Ok(head);
    }
    // No model gets what stays here, for what it writes would count as from the open chats.
    let (mut log, mut text) = (whole_log, head.as_ref().map(stored::Head::text));
    let (unshared, chats) = (retracted.chats, Chats::now(dir));
    let (mut retracted, _) = Retracted::open(unshared, Some(&mut log), text.as_mut(), Some(&chats));
    retracted.filter_sources(project.share_mode, Some(&mut log), text.as_mut(), &all_rows);
    let record = head.as_ref().map(|h| h.record.clone()).unwrap_or_default();
    let since = match mode {
        Mode::All | Mode::Retract => None,
        Mode::Changed => record
            .consolidated_at
            .max(lock(&jobs.last).get(project_id).copied()),
    };
    // Only chats that share with the project: `project_cards` leaves out the others.
    let mut rows = retracted.cards(all_rows);
    // One that stays here since its card was written gives the notebook nothing more.
    rows.retain(|(chat, _)| !crate::chat::references::saved_chat_stays(dir, &chat.id));
    let cards = project_notebook::cards_since(rows, since);
    let reference = if cards.is_empty() {
        None
    } else {
        choose(cards.iter().filter_map(|(s, _)| s.model.clone()).collect()).await
    };
    let mut from: Vec<Given> = (cards.iter())
        .map(|(chat, _)| Given::Chat(chat.id.clone()))
        .collect();
    from.extend((head.iter()).map(|head| Given::Artifact(head.envelope.id.to_string())));
    let decisions = decision_log::stored::find(&artifacts, project_id)?;
    from.extend(decisions.map(|log| Given::Artifact(log.id.to_string())));
    let open = sources(Some(&log), text.as_ref());
    from.push(Given::Text(kept_here::asking(dir, open)));
    let result = crate::chat::egress::only_while(
        GivenSoFar::of(from).open(dir),
        consolidate_into(
            host,
            &artifacts,
            &project,
            &cards,
            &retracted.withdrawn,
            trigger,
            reference,
        ),
    )
    .await;
    lock(&jobs.last).insert(project_id.to_string(), Utc::now());
    result.map(|saved| saved.or(head))
}

/// Saves `head` without the sections built only from chats that no longer share
/// ([`project_notebook::retract`]); returns the new head when it removed any.
fn drop_retracted(
    host: &dyn Host,
    artifacts: &ArtifactStore,
    project: &Project,
    head: Option<&stored::Head>,
    retracted: &Retracted,
    tainted: &[String],
) -> Result<Option<stored::Head>, ChatError> {
    let Some(head) = head else {
        return Ok(None);
    };
    let Some((markdown, record)) =
        project_notebook::retract(&head.markdown, &head.record, &retracted.chats, tainted)
    else {
        return Ok(None);
    };
    let author = stored::Author::Cortex { model: None };
    let message = "Removed what came from chats that no longer share";
    if stored::save(artifacts, project, &markdown, &record, author, message)?.is_none() {
        return Ok(None);
    }
    host.emit(ChatEvent::Notebook {
        conversation_id: String::new(),
        project_id: project.id.clone(),
    });
    stored::load(artifacts, &project.id)
}

/// Asks the model (or the extract) for the sections, then merges and saves them
/// ([`save_merged`]). Returns the new head when it saved.
async fn consolidate_into(
    host: &dyn Host,
    artifacts: &ArtifactStore,
    project: &Project,
    cards: &[(ConversationSummary, ChatCard)],
    withdrawn: &[String],
    trigger: Option<&str>,
    reference: Option<String>,
) -> Result<Option<stored::Head>, ChatError> {
    if cards.is_empty() {
        return Ok(None);
    }
    let dir = host.config_dir()?;
    let before = stored::load(artifacts, &project.id)?;
    let (markdown, record) = before
        .map(|h| {
            let mut text = h.text();
            text.set_apart(&Chats::now(&dir));
            (text.markdown, text.record)
        })
        .unwrap_or_default();
    let ask = reference.clone().map(|reference| {
        move |prompt: String| async move {
            super::cards::ask_model(
                host,
                &reference,
                prompt,
                REPLY_TOKENS,
                NOTEBOOK_SECS,
                "notebook",
            )
            .await
        }
    });
    let Some((proposals, by)) =
        project_notebook::consolidate(&project.name, &markdown, &record, cards, withdrawn, ask)
            .await
    else {
        return Ok(None);
    };
    let model = reference.filter(|_| by == WrittenBy::Model);
    save_merged(
        host,
        artifacts,
        project,
        &proposals,
        model,
        cards.len(),
        trigger,
    )
}

/// Merges `proposals` into the notebook as it is now, not as it was when the model was asked
/// (the person may have saved meanwhile, and their edit wins), and saves one version by Cortex
/// when anything changed; then tells the window. Returns the new head when it saved.
pub(super) fn save_merged(
    host: &dyn Host,
    artifacts: &ArtifactStore,
    project: &Project,
    proposals: &[project_notebook::Proposal],
    model: Option<String>,
    chats: usize,
    trigger: Option<&str>,
) -> Result<Option<stored::Head>, ChatError> {
    let now = stored::load(artifacts, &project.id)?;
    let (markdown, record) = now
        .as_ref()
        .map(|h| (h.markdown.clone(), h.record.clone()))
        .unwrap_or_default();
    let proposals = &record.beside(&markdown, proposals, &Chats::now(&host.config_dir()?));
    let Some((merged, next)) = project_notebook::merge(&markdown, &record, proposals, Utc::now())
    else {
        return Ok(None);
    };
    let message = match chats {
        1 => "Updated from 1 chat".to_string(),
        n => format!("Updated from {n} chats"),
    };
    let author = stored::Author::Cortex { model };
    if stored::save(artifacts, project, &merged, &next, author, &message)?.is_none() {
        return Ok(None);
    }
    host.emit(ChatEvent::Notebook {
        conversation_id: trigger.unwrap_or_default().to_string(),
        project_id: project.id.clone(),
    });
    stored::load(artifacts, &project.id)
}

#[cfg(test)]
mod tests;
