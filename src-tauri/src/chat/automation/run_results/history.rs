//! Local routine results. No joins by name, chat, current settings or activity timestamp.

use super::{ArtifactStore, Envelope, Invocation, Path, REPORT};
use cortex_artifacts::Uuid7;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub(crate) struct RoutineOutput {
    pub artifact_id: Uuid7,
    pub version_id: Uuid7,
    pub report: bool,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub(crate) enum RoutineResults {
    Unavailable,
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
    resolve(
        &ArtifactStore::local(dir).list(),
        agent,
        task,
        run,
        expected,
    )
}

pub(super) fn resolve(
    artifacts: &[Envelope],
    agent: &str,
    task: &str,
    run: &str,
    expected: Option<(Uuid7, Uuid7)>,
) -> RoutineResults {
    let mut snapshot = None;
    let mut outputs = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for artifact in artifacts {
        let Some(binding) = artifact
            .provenance
            .run_outputs
            .iter()
            .flatten()
            .find(|o| o.invocation.agent_run.run_id.as_str() == run)
        else {
            continue;
        };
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
        outputs.push(RoutineOutput {
            artifact_id: artifact.id,
            version_id: binding.version_id,
            report: artifact
                .subtype
                .as_ref()
                .is_some_and(|s| s.as_str() == REPORT),
        });
    }
    let Some(invocation) = snapshot else {
        return RoutineResults::Unavailable;
    };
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
