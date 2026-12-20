//! Local Code activity transitions and project ownership.
use super::*;

/// Same completion rule as the board. A merge and its automatic cleanup are
/// one merge, never a second task completion.
pub(super) fn record_activity(dir: &Path, before: Option<&CodeTask>, task: &CodeTask) {
    use cortex_store::activity_days::{record, Event, Source};
    let done = |t: &CodeTask| {
        matches!(
            super::super::resting(t),
            super::super::TaskActivity::Archived
        ) || (t.last_run.is_some()
            && matches!(super::super::resting(t), super::super::TaskActivity::Idle))
    };
    let repo = task.repo_id.clone();
    let (source, id, at) = if let Some(m) = &task.merged {
        if before.is_none_or(|t| t.merged.is_some()) {
            return;
        }
        let identity = match m.via {
            // Merges found in the repository history were not confirmed here.
            super::super::MergeVia::Elsewhere => return,
            super::super::MergeVia::Local => m.result.as_ref().unwrap_or(&m.commit).clone(),
            super::super::MergeVia::Forge => {
                format!("pr:{}", task.pr.as_ref().map_or(0, |p| p.number))
            }
        };
        let id = format!("merge:{repo}:{identity}");
        (Source::Merge { repo }, id, m.at)
    } else if before.is_none() {
        (
            Source::Code { repo },
            format!("code:{}", task.id),
            task.created_at,
        )
    } else if done(task) && !before.is_some_and(done) {
        (
            Source::Code { repo },
            format!("code:{}:{}", task.id, task.updated_at),
            task.updated_at,
        )
    } else {
        return;
    };
    if task
        .conversations
        .iter()
        .any(|id| store::load_conversation(dir, id).is_ok_and(|c| c.confidential || c.temporary))
    {
        return;
    }
    let project = find_repo(dir, &task.repo_id)
        .ok()
        .and_then(|r| repo_project(&store::load_projects(dir), &r));
    record(
        dir,
        Event {
            source,
            id,
            at,
            project,
            target: task.id.clone(),
        },
    );
}

/// As in repo-label.ts, prefer an explicit link over an unambiguous folder match.
pub(crate) fn repo_project(projects: &[store::Project], repo: &Repo) -> Option<String> {
    fn folder(path: &str) -> String {
        let path = path.replace('\\', "/").trim_end_matches('/').to_owned();
        if path.as_bytes().get(1) == Some(&b':') {
            path.to_lowercase()
        } else {
            path
        }
    }
    if let Some(owner) = projects.iter().find(|p| p.repo_ids.contains(&repo.id)) {
        return Some(owner.id.clone());
    }
    let root = folder(&repo.path);
    let mut owners = projects.iter().filter(|p| {
        p.sources
            .iter()
            .any(|s| s.kind == store::ProjectSourceKind::Folder && folder(&s.target) == root)
    });
    let owner = owners.next()?;
    owners.next().is_none().then(|| owner.id.clone())
}
