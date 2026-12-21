//! Resolve the local activity index against current sources before exposing any totals.
use crate::chat::{
    agents, artifacts::ArtifactStore, code, error::ChatError, project_tasks, store, tasks,
};
use chrono::{DateTime, Datelike, Local, NaiveDate, TimeZone, Utc};
use cortex_store::activity_days::{self as index, Event, Source};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
};

#[cfg(test)]
mod tests;

pub(crate) fn submitted(dir: &Path, c: &store::Conversation, turn: &str) {
    if c.temporary
        || c.confidential
        || c.workdir.is_some()
        || c.agent_id.is_some()
        || c.task_id.is_some()
        || c.code_task_id.is_some()
    {
        return;
    }
    index::record(
        dir,
        Event {
            id: format!("chat:{turn}"),
            source: Source::Chat,
            target: c.id.clone(),
            project: c.project_id.clone(),
            at: c.updated_at,
        },
    );
}

pub(crate) fn started(
    dir: &Path,
    c: &store::Conversation,
    run: &str,
    agent: Option<&agents::Agent>,
    task: Option<&str>,
) {
    if c.temporary
        || c.confidential
        || agent.is_some_and(|a| super::run_results::classification(dir, a, false).stays_here())
    {
        return;
    }
    index::record(
        dir,
        Event {
            id: format!("run:{run}"),
            at: Utc::now(),
            project: c.project_id.clone(),
            target: run.into(),
            source: Source::Run {
                chat: c.id.clone(),
                agent: agent.map(|a| a.id.clone()),
                task: task.map(String::from),
                report: None,
            },
        },
    );
}

/// A pending start is not proof of a public result. If publication fails we cannot
/// recheck the final classification. Never erase a previous successful publication.
pub(crate) fn forget_pending(dir: &Path, run: &str) {
    index::forget(dir, |e| {
        e.target == run && matches!(e.source, Source::Run { report: None, .. })
    });
}

pub(crate) fn report(dir: &Path, run: &str, artifact: &cortex_artifacts::Envelope) {
    let _ = index::change(dir, |h| {
        h.events.retain_mut(|e| {
            if let Source::Run { report, .. } = &mut e.source {
                if e.target == run {
                    if artifact.classification.stays_here() {
                        return false;
                    }
                    *report = artifact
                        .provenance
                        .run_outputs
                        .iter()
                        .flatten()
                        .find(|o| o.invocation.agent_run.run_id.as_str() == run)
                        .map(|o| (artifact.id.to_string(), o.version_id.to_string()));
                }
            }
            true
        });
        ((), true)
    });
}

#[derive(Clone, Copy, Debug, Serialize, Hash, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum DayKind {
    Chat,
    Task,
    Code,
    Merge,
    Run,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct DayItem {
    kind: DayKind,
    id: String,
    at: DateTime<Utc>,
    title: String,
    project: Option<String>,
    chat: Option<String>,
    repo: Option<String>,
    report: Option<String>,
    version: Option<usize>,
}

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct DayCounts {
    chats: usize,
    tasks: usize,
    merges: usize,
    runs: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ActivityMonth {
    today: String,
    since: Option<String>,
    day: String,
    incomplete: bool,
    days: BTreeMap<String, DayCounts>,
    items: Vec<DayItem>,
    more: bool,
}

struct Sources<'a> {
    dir: &'a Path,
    store: ArtifactStore,
    projects: Vec<store::Project>,
    chats: HashMap<String, store::ConversationSummary>,
    lists: HashMap<String, project_tasks::List>,
    reports: HashMap<String, cortex_artifacts::Envelope>,
    repos: Vec<code::Repo>,
    agents: HashSet<String>,
    tasks: HashSet<String>,
}

impl<'a> Sources<'a> {
    fn new(dir: &'a Path) -> Self {
        Self {
            dir,
            store: ArtifactStore::local(dir),
            projects: store::load_projects(dir),
            chats: store::list_conversations(dir)
                .into_iter()
                .filter(|c| !c.confidential)
                .map(|c| (c.id.clone(), c))
                .collect(),
            lists: HashMap::new(),
            reports: HashMap::new(),
            repos: code::list_repos(dir),
            agents: agents::load(dir).into_iter().map(|a| a.id).collect(),
            tasks: tasks::load(dir).into_iter().map(|t| t.id).collect(),
        }
    }

    fn resolve(&mut self, e: &Event) -> Option<DayItem> {
        let mut row = DayItem {
            kind: DayKind::Chat,
            id: e.target.clone(),
            at: e.at,
            title: String::new(),
            project: e.project.clone(),
            chat: None,
            repo: None,
            report: None,
            version: None,
        };
        match &e.source {
            Source::Chat => {
                let c = self.chats.get(&e.target)?;
                if c.agent_id.is_some()
                    || c.task_id.is_some()
                    || c.code_task_id.is_some()
                    || c.workdir.is_some()
                {
                    return None;
                }
                row.title = c.title.clone();
                row.project = c.project_id.clone();
            }
            Source::Task { list } => {
                if !self.lists.contains_key(list) {
                    let envelope = self.store.load(&list.parse().ok()?).ok()?;
                    if envelope.classification.stays_here()
                        || !project_tasks::stored::is_list_of(&envelope, e.project.as_deref()?)
                    {
                        return None;
                    }
                    self.lists.insert(
                        list.clone(),
                        project_tasks::stored::head(&self.store, &envelope).ok()?,
                    );
                }
                let t = self.lists.get(list)?.get(&e.target)?;
                if !matches!(
                    t.status,
                    project_tasks::Status::Open | project_tasks::Status::Done
                ) || t
                    .source
                    .as_ref()
                    .is_some_and(|s| !self.chats.contains_key(&s.chat))
                {
                    return None;
                }
                row.kind = DayKind::Task;
                row.title = t.title.clone();
            }
            Source::Code { repo } | Source::Merge { repo } => {
                let r = self.repos.iter().find(|r| &r.id == repo)?;
                let t = code::load_task(self.dir, &e.target).ok()?;
                if &t.repo_id != repo
                    || t.conversations
                        .iter()
                        .any(|id| !self.chats.contains_key(id))
                {
                    return None;
                }
                row.kind = if matches!(e.source, Source::Merge { .. }) {
                    t.merged?;
                    DayKind::Merge
                } else {
                    DayKind::Code
                };
                row.title = t.title;
                row.repo = Some(repo.clone());
                row.project = code::repo_project(&self.projects, r);
                row.chat = t.conversations.first().cloned();
            }
            Source::Run {
                chat,
                agent,
                task,
                report,
            } => {
                let c = self.chats.get(chat)?;
                if agent.as_ref().is_some_and(|a| !self.agents.contains(a))
                    || task.as_ref().is_some_and(|t| !self.tasks.contains(t))
                {
                    return None;
                }
                row.kind = DayKind::Run;
                row.chat = Some(chat.clone());
                row.project = c.project_id.clone();
                row.title = c.title.clone();
                if let Some((id, version)) = report {
                    if !self.reports.contains_key(id) {
                        self.reports
                            .insert(id.clone(), self.store.load(&id.parse().ok()?).ok()?);
                    }
                    let a = self.reports.get(id)?;
                    if a.classification.stays_here() {
                        return None;
                    }
                    row.version = Some(
                        a.versions
                            .iter()
                            .position(|v| v.id.to_string() == *version)?,
                    );
                    row.report = Some(id.clone());
                    row.title = a.title.clone();
                }
            }
        }
        if row
            .project
            .as_ref()
            .is_some_and(|id| !self.projects.iter().any(|p| &p.id == id))
        {
            return None;
        }
        Some(row)
    }
}

pub(crate) fn month(
    dir: &Path,
    day: Option<NaiveDate>,
    project: Option<String>,
    offset: usize,
) -> Result<ActivityMonth, ChatError> {
    query(dir, day, project.as_deref(), offset, Utc::now(), &Local)
}

const PAGE: usize = 25;

fn query(
    dir: &Path,
    day: Option<NaiveDate>,
    project: Option<&str>,
    offset: usize,
    now: DateTime<Utc>,
    zone: &impl TimeZone,
) -> Result<ActivityMonth, ChatError> {
    // Converting each UTC instant to its civil date uses both local midnight
    // boundaries, even when the day has 23 or 25 hours.
    let date = |t: DateTime<Utc>| t.with_timezone(zone).date_naive();
    let today = date(now);
    let day = day.unwrap_or(today);
    if day > today || day < date(now - chrono::Duration::days(366)) {
        return Err(ChatError::Invalid("Activity history unavailable".into()));
    }
    let month = |d: NaiveDate| (d.year(), d.month());
    index::change(dir, |h| {
        let mut out = ActivityMonth {
            today: today.to_string(),
            since: h.since.map(|s| date(s).to_string()),
            day: day.to_string(),
            incomplete: h.incomplete,
            days: BTreeMap::new(),
            items: Vec::new(),
            more: false,
        };
        let mut sources = None;
        let mut distinct = HashMap::new();
        let mut ids = HashSet::new();
        h.events.retain(|e| {
            if !ids.insert(e.id.clone()) {
                return false;
            }
            let d = date(e.at);
            if d > today
                || month(d) != month(day)
                || project.is_some() && project != e.project.as_deref()
            {
                return true;
            }
            let Some(row) = sources.get_or_insert_with(|| Sources::new(dir)).resolve(e) else {
                return false;
            };
            if project.is_some() && project != row.project.as_deref() {
                return true;
            }
            let identity = match &e.source {
                Source::Task { list } => format!("{list}:{}", e.target),
                Source::Merge { .. } => e.id.clone(),
                _ => e.target.clone(),
            };
            let slot = distinct.entry((d, row.kind, identity)).or_insert(None);
            if slot.as_ref().is_none_or(|old: &DayItem| old.at < row.at) {
                *slot = Some(row);
            }
            true
        });
        for ((d, kind, _), row) in distinct {
            let counts = out.days.entry(d.to_string()).or_default();
            match kind {
                DayKind::Chat => counts.chats += 1,
                DayKind::Task | DayKind::Code => counts.tasks += 1,
                DayKind::Merge => counts.merges += 1,
                DayKind::Run => counts.runs += 1,
            }
            if d == day {
                out.items.extend(row);
            }
        }
        out.items
            .sort_by(|a, b| b.at.cmp(&a.at).then(a.id.cmp(&b.id)));
        out.more = out.items.len() > offset.saturating_add(PAGE);
        out.items = out.items.into_iter().skip(offset).take(PAGE).collect();
        (out, false)
    })
    .map_err(ChatError::Invalid)
}
