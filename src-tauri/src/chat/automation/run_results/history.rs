//! Local routine results. No joins by name, chat, current settings or activity timestamp.

use super::{ArtifactStore, Envelope, Invocation, Path, REPORT};
use crate::chat::store::may_summarize_results;
use cortex_artifacts::{ArtifactType, RunOutput, Uuid7};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub(crate) struct RoutineOutput {
    pub artifact_id: Uuid7,
    pub version_id: Uuid7,
    pub report: bool,
    pub title: String,
    pub artifact_type: ArtifactType,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub(crate) enum RoutineResults {
    Unavailable,
    /// The run is known, but its chat or its report is private: the window says so and shows the
    /// chat, without naming any result.
    Private,
    Recorded {
        invocation: Box<Invocation>,
        outputs: Vec<RoutineOutput>,
    },
}

/// A report is the anchor: a surviving file alone cannot prove that the report is available.
/// Recheck the requested pair when the caller already has a link (e.g. after a deletion).
pub(crate) fn lookup(
    dir: &Path,
    agent: &str,
    task: &str,
    run: &str,
    expected: Option<(Uuid7, Uuid7)>,
) -> RoutineResults {
    let artifacts = ArtifactStore::local(dir).list();
    let result = collect(
        bindings(&artifacts).filter(|(_, b)| {
            let identity = &b.invocation.agent_run;
            identity.agent_id.as_str() == agent
                && identity.task_id.as_ref().map(|task| task.as_str()) == Some(task)
                && identity.run_id.as_str() == run
        }),
        agent,
        task,
        expected,
        true,
    );
    let RoutineResults::Recorded { invocation, .. } = &result else {
        return result;
    };
    match may_summarize_results(dir, invocation.chat_id.as_str()) {
        Some(true) => result,
        Some(false) => RoutineResults::Private,
        None => RoutineResults::Unavailable,
    }
}

type Binding<'a> = (&'a Envelope, &'a RunOutput);

fn bindings(artifacts: &[Envelope]) -> impl Iterator<Item = Binding<'_>> {
    artifacts.iter().flat_map(|artifact| {
        artifact
            .provenance
            .run_outputs
            .iter()
            .flatten()
            .map(move |b| (artifact, b))
    })
}

/// A single manifest scan for the agent page's twelve visible chats. Include even bindings
/// outside the requested chats in each group: a contradictory copy invalidates the whole run.
pub(crate) fn for_chats(dir: &Path, agent: &str, chats: &[String]) -> Vec<RoutineResults> {
    if chats.is_empty() || chats.len() > 12 {
        return vec![];
    }
    let allowed: HashSet<_> = chats
        .iter()
        .map(String::as_str)
        .filter(|id| may_summarize_results(dir, id) == Some(true))
        .collect();
    if allowed.is_empty() {
        return vec![];
    }
    let artifacts = ArtifactStore::local(dir).list();
    let mut groups = HashMap::<_, Vec<_>>::new();
    for (artifact, binding) in bindings(&artifacts) {
        let identity = &binding.invocation.agent_run;
        // A run ID is durable within one agent/task invocation, not a global key. Keeping the
        // other identities in the key prevents one agent's valid results being hidden by another
        // agent's contradictory copy (and makes the result independent of manifest order).
        groups
            .entry((
                identity.agent_id.as_str(),
                identity.task_id.as_ref().map(|task| task.as_str()),
                identity.run_id.as_str(),
            ))
            .or_default()
            .push((artifact, binding));
    }
    let mut rows = Vec::new();
    for (id, group) in groups {
        let invocation = &group[0].1.invocation;
        let identity = &invocation.agent_run;
        if identity.agent_id.as_str() != agent
            || !allowed.contains(invocation.chat_id.as_str())
            || may_summarize_results(dir, invocation.chat_id.as_str()) != Some(true)
        {
            continue;
        }
        let Some(task) = &identity.task_id else {
            continue;
        };
        let result = collect(group, agent, task.as_str(), None, true);
        if matches!(result, RoutineResults::Recorded { .. }) {
            rows.push((identity.started_at.at(), id, result));
        }
    }
    rows.sort_unstable_by_key(|(time, id, _)| (std::cmp::Reverse(*time), *id));
    rows.into_iter().map(|(_, _, row)| row).collect()
}

/// The writer checks all evidence, including private results, before accepting a retry.
pub(super) fn resolve(
    artifacts: &[Envelope],
    agent: &str,
    task: &str,
    run: &str,
    expected: Option<(Uuid7, Uuid7)>,
) -> RoutineResults {
    collect(
        bindings(artifacts).filter(|(_, b)| {
            let identity = &b.invocation.agent_run;
            identity.agent_id.as_str() == agent
                && identity.task_id.as_ref().map(|task| task.as_str()) == Some(task)
                && identity.run_id.as_str() == run
        }),
        agent,
        task,
        expected,
        false,
    )
}

fn collect<'a>(
    group: impl IntoIterator<Item = Binding<'a>>,
    agent: &str,
    task: &str,
    expected: Option<(Uuid7, Uuid7)>,
    summary: bool,
) -> RoutineResults {
    let mut snapshot = None;
    let mut outputs = Vec::new();
    let mut private_reports = 0;
    let mut seen = HashSet::new();
    for (artifact, binding) in group {
        let invocation = &binding.invocation;
        let identity = &invocation.agent_run;
        if identity.agent_id.as_str() != agent
            || identity.task_id.as_ref().map(|t| t.as_str()) != Some(task)
            || snapshot.is_some_and(|s| s != invocation)
            || !seen.insert(artifact.id)
        {
            return RoutineResults::Unavailable;
        }
        snapshot = Some(invocation);
        let report = artifact
            .subtype
            .as_ref()
            .is_some_and(|s| s.as_str() == REPORT);
        if summary && artifact.classification.stays_here() {
            private_reports += usize::from(report);
            continue;
        }
        // The panel cannot show this type, so there is no version to open.
        if summary && crate::chat::canvas::kind_of(artifact.artifact_type).is_none() {
            continue;
        }
        outputs.push(RoutineOutput {
            artifact_id: artifact.id,
            version_id: binding.version_id,
            report,
            artifact_type: artifact.artifact_type,
            title: artifact
                .title
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or_default()
                .into(),
        });
    }
    let Some(invocation) = snapshot else {
        return RoutineResults::Unavailable;
    };
    // Every binding agreed, and the run's only report may not be named here.
    if private_reports == 1 && !outputs.iter().any(|o| o.report) {
        return RoutineResults::Private;
    }
    if outputs.iter().filter(|o| o.report).count() != 1
        || expected.is_some_and(|pair| {
            !outputs
                .iter()
                .any(|o| (o.artifact_id, o.version_id) == pair)
        })
    {
        return RoutineResults::Unavailable;
    }
    outputs.sort_by_key(|o| (!o.report, o.artifact_id));
    RoutineResults::Recorded {
        invocation: Box::new(invocation.clone()),
        outputs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_inference_from_birth_or_conflicting_snapshots() {
        use super::super::tests::{agent, run_with, task};
        let dir = tempfile::tempdir().unwrap();
        let (agent, task) = (agent(false), task("daily"));
        let run = run_with(&agent, &task, &[], cortex_artifacts::RunTrigger::Manual);
        super::super::write(dir.path(), &run, &run.id).unwrap();
        let report = ArtifactStore::local(dir.path()).list().remove(0);
        let missing = |artifacts: Vec<Envelope>| {
            assert!(matches!(
                resolve(&artifacts, &agent.id, &task.id, &run.id, None),
                RoutineResults::Unavailable
            ))
        };
        let mut legacy = report.clone();
        legacy.provenance.run_outputs = None;
        legacy.validate().unwrap();
        missing(vec![legacy]);
        let mut other = report.clone();
        other.id = Uuid7::new();
        missing(vec![report.clone(), other.clone()]);
        other.subtype = None;
        other.provenance.run_outputs.as_mut().unwrap()[0]
            .invocation
            .model = "local/other".into();
        other.validate().unwrap();
        missing(vec![report.clone(), other]);
        assert!(matches!(
            resolve(&[report], &agent.id, "another", &run.id, None),
            RoutineResults::Unavailable
        ));
    }
}
