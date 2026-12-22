//! Task statuses from turn events, the queue and its limit, and the resting status.

use super::*;
use std::process::Command;

fn started(id: &str) -> ChatEvent {
    ChatEvent::Started {
        conversation_id: id.into(),
    }
}

fn question(id: &str) -> ChatEvent {
    ChatEvent::Question {
        conversation_id: id.into(),
        call_id: "q".into(),
        question: "Which?".into(),
        options: vec![],
    }
}

fn tool_end(id: &str) -> ChatEvent {
    ChatEvent::ToolEnd {
        widget: None,
        conversation_id: id.into(),
        call_id: "q".into(),
        output: "A".into(),
        is_error: false,
    }
}

fn error(id: &str) -> ChatEvent {
    ChatEvent::Error {
        conversation_id: id.into(),
        message: "boom".into(),
        failed: Vec::new(),
    }
}

fn text(id: &str) -> ChatEvent {
    ChatEvent::Text {
        conversation_id: id.into(),
        text: "hi".into(),
    }
}

/// Feeds `event` to the runs as the turn layer does; returns the task whose status changed.
fn feed(runs: &mut Runs<()>, event: &ChatEvent) -> Option<String> {
    signal(event).and_then(|(conversation, s)| runs.observe(conversation, s))
}

fn task(state: TaskState, last_run: Option<RunEnd>) -> CodeTask {
    let now = Utc::now();
    CodeTask {
        id: "t".into(),
        repo_id: "r".into(),
        title: "T".into(),
        branch: "cortex/t".into(),
        base_branch: None,
        base_commit: "abc".into(),
        worktree: "/nowhere".into(),
        state,
        conversations: vec!["c".into()],
        snapshot: None,
        check: None,
        last_run: last_run.map(|end| LastRun {
            run_id: None,
            conversation_id: None,
            unverified: None,
            limit: None,
            end,
            at: now,
            changes: None,
        }),
        environment: Default::default(),
        pr: None,
        merged: None,
        last_tip: None,
        closed: false,
        agent: None,
        agent_sessions: Vec::new(),
        agent_usage: Default::default(),
        created_at: now,
        updated_at: now,
    }
}

#[test]
fn a_turns_events_make_its_status() {
    let mut runs: Runs<()> = Runs::default();
    assert_eq!(runs.admit("c", "t", 3, ()), Some(()));
    assert_eq!(runs.live("t"), Some(TaskActivity::Running));
    // Streaming text changes nothing, and costs no lookup.
    assert_eq!(signal(&text("c")), None);
    assert_eq!(feed(&mut runs, &started("c")), None);
    // A question makes it need the user; its answer (the tool's end) makes it run again.
    assert_eq!(feed(&mut runs, &question("c")), Some("t".into()));
    assert_eq!(
        runs.live("t"),
        Some(TaskActivity::NeedsYou {
            reason: Waiting::Question
        })
    );
    assert_eq!(feed(&mut runs, &tool_end("c")), Some("t".into()));
    assert_eq!(runs.live("t"), Some(TaskActivity::Running));
    // An approval, reported by the turn's host.
    assert_eq!(
        runs.observe("c", Signal::Waiting(Waiting::Approval)),
        Some("t".into())
    );
    assert_eq!(
        runs.live("t"),
        Some(TaskActivity::NeedsYou {
            reason: Waiting::Approval
        })
    );
    assert_eq!(runs.observe("c", Signal::Resumed), Some("t".into()));
    // A tool ending while nothing waits is no change.
    assert_eq!(feed(&mut runs, &tool_end("c")), None);
    // An error shows when the turn ends.
    assert_eq!(feed(&mut runs, &error("c")), None);
    let (ended, next) = runs.end("c", 3);
    assert_eq!(
        ended,
        Some(Ended {
            task: "t".into(),
            failed: true
        })
    );
    assert!(next.is_empty());
    assert_eq!(runs.live("t"), None);
    // Events of a chat that is not a task turn are ignored.
    assert_eq!(feed(&mut runs, &question("other")), None);
}

#[test]
fn the_limit_is_kept_and_the_queue_is_first_in_first_out() {
    let mut runs: Runs<&str> = Runs::default();
    assert_eq!(runs.admit("a", "ta", 1, "a"), Some("a"));
    assert_eq!(runs.admit("b", "tb", 1, "b"), None);
    assert_eq!(runs.admit("c", "tc", 1, "c"), None);
    assert_eq!(runs.live("tb"), Some(TaskActivity::Queued { position: 1 }));
    assert_eq!(runs.live("tc"), Some(TaskActivity::Queued { position: 2 }));
    assert_eq!(runs.queued(), ["tb", "tc"]);

    // The running one finishes: the first queued starts, the other moves up.
    let (ended, next) = runs.end("a", 1);
    assert_eq!(ended.map(|e| e.task), Some("ta".into()));
    assert_eq!(next.len(), 1);
    assert_eq!((next[0].task.as_str(), next[0].item), ("tb", "b"));
    assert_eq!(runs.live("tb"), Some(TaskActivity::Running));
    assert_eq!(runs.live("tc"), Some(TaskActivity::Queued { position: 1 }));

    // While one is queued, a new turn goes behind it even if a slot looks free.
    let (_, next) = runs.end("b", 1);
    assert_eq!(next[0].item, "c");
    assert_eq!(runs.admit("d", "td", 2, "d"), Some("d"));
    assert_eq!(runs.admit("e", "te", 2, "e"), None);
    assert_eq!(runs.admit("f", "tf", 2, "f"), None);
    assert_eq!(runs.live("te"), Some(TaskActivity::Queued { position: 1 }));
}

#[test]
fn a_fast_continue_waits_for_the_previous_result_even_with_a_free_slot() {
    let mut runs = Runs::default();
    assert_eq!(runs.admit("chat", "task", 2, "first"), Some("first"));
    runs.observe("chat", Signal::Failed);
    // ChatState can already accept another send while the first result is being saved.
    assert_eq!(runs.admit("chat", "task", 2, "second"), None);
    assert!(runs.pump(3).is_empty());
    assert!(runs.ending("chat").unwrap().failed);
    let (ended, next) = runs.end("chat", 2);
    assert!(ended.unwrap().failed);
    assert_eq!(next.len(), 1);
    assert_eq!(next[0].item, "second");
    assert!(!runs.ending("chat").unwrap().failed);
    assert_eq!(runs.live("task"), Some(TaskActivity::Running));
    assert!(runs.end("chat", 2).1.is_empty());
    assert_eq!(runs.live("task"), None);
}

#[test]
fn a_slot_frees_on_fail_and_cancel_and_a_queued_turn_can_leave() {
    let mut runs: Runs<u8> = Runs::default();
    runs.admit("a", "ta", 1, 1);
    runs.admit("b", "tb", 1, 2);
    runs.admit("c", "tc", 1, 3);
    runs.admit("d", "td", 1, 4);
    // A queued turn cancelled leaves the queue; those behind it move up.
    assert_eq!(runs.withdraw("b"), Some(("tb".into(), 2)));
    assert_eq!(runs.withdraw("b"), None);
    assert_eq!(runs.live("tb"), None);
    assert_eq!(runs.live("tc"), Some(TaskActivity::Queued { position: 1 }));
    assert_eq!(runs.live("td"), Some(TaskActivity::Queued { position: 2 }));
    // A failed turn frees its slot like any other end.
    runs.observe("a", Signal::Failed);
    let (ended, next) = runs.end("a", 1);
    assert!(ended.unwrap().failed);
    assert_eq!(next[0].item, 3);
    // So does a cancelled one (its turn returns too).
    let (_, next) = runs.end("c", 1);
    assert_eq!(next[0].item, 4);
    // Ending a turn that is not there changes nothing.
    assert_eq!(runs.end("zz", 1).0, None);
}

#[test]
fn raising_the_limit_starts_queued_turns_and_lowering_it_starts_none() {
    let mut runs: Runs<u8> = Runs::default();
    runs.admit("a", "ta", 1, 1);
    runs.admit("b", "tb", 1, 2);
    runs.admit("c", "tc", 1, 3);
    let started = runs.pump(2);
    assert_eq!(started.iter().map(|s| s.item).collect::<Vec<_>>(), [2]);
    assert!(runs.pump(2).is_empty());
    // Lowered to one with two running: the first to end frees nothing for the queue.
    let (_, next) = runs.end("a", 1);
    assert!(next.is_empty());
    let (_, next) = runs.end("b", 1);
    assert_eq!(next[0].item, 3);
}

#[test]
fn a_task_with_two_busy_chats_shows_the_most_urgent() {
    let mut runs: Runs<()> = Runs::default();
    runs.admit("c1", "t", 3, ());
    runs.admit("c2", "t", 3, ());
    runs.observe("c2", Signal::Waiting(Waiting::Approval));
    assert_eq!(
        runs.live("t"),
        Some(TaskActivity::NeedsYou {
            reason: Waiting::Approval
        })
    );
    runs.end("c2", 3);
    assert_eq!(runs.live("t"), Some(TaskActivity::Running));
}

#[test]
fn unverified_changes_need_attention_after_reload() {
    let mut t = task(TaskState::Active, Some(RunEnd::Changes));
    for (reason, rest) in [
        (
            Unverified::TestsFailed,
            TaskActivity::NeedsYou {
                reason: Waiting::Unverified,
            },
        ),
        // No test run, or a doubt about it: still work to review, with a note.
        (Unverified::NoTest, TaskActivity::ToReview),
        (Unverified::TestsChanged, TaskActivity::ToReview),
        (Unverified::CheckIncomplete, TaskActivity::ToReview),
    ] {
        t.last_run.as_mut().unwrap().unverified = Some(reason);
        let saved: CodeTask = serde_json::from_value(serde_json::to_value(&t).unwrap()).unwrap();
        assert_eq!(saved.last_run.as_ref().unwrap().unverified, Some(reason));
        assert_eq!(resting(&saved), rest);
    }
    // A limit stop wins over a missing check.
    t.last_run.as_mut().unwrap().limit = Some(crate::chat::store::TurnLimit::Cost);
    t.last_run.as_mut().unwrap().unverified = Some(Unverified::Announcement);
    assert_eq!(
        resting(&t),
        TaskActivity::NeedsYou {
            reason: Waiting::Limit
        }
    );
    // A record from before R13.7a has no such field.
    let mut old = serde_json::to_value(&t).unwrap();
    old["lastRun"].as_object_mut().unwrap().remove("unverified");
    let old: CodeTask = serde_json::from_value(old).unwrap();
    assert_eq!(old.last_run.unwrap().unverified, None);
}

#[test]
fn a_limit_takes_precedence_over_changes() {
    let mut t = task(TaskState::Active, Some(RunEnd::Changes));
    t.last_run.as_mut().unwrap().limit = Some(crate::chat::store::TurnLimit::Cost);
    assert_eq!(
        resting(&t),
        TaskActivity::NeedsYou {
            reason: Waiting::Limit
        }
    );
}

#[test]
fn the_resting_status_follows_the_last_run() {
    assert_eq!(resting(&task(TaskState::Active, None)), TaskActivity::Idle);
    assert_eq!(
        resting(&task(TaskState::Active, Some(RunEnd::Changes))),
        TaskActivity::ToReview
    );
    assert_eq!(
        resting(&task(TaskState::Active, Some(RunEnd::NoChanges))),
        TaskActivity::Idle
    );
    assert_eq!(
        resting(&task(TaskState::Active, Some(RunEnd::Failed))),
        TaskActivity::NeedsYou {
            reason: Waiting::Failed
        }
    );
    assert_eq!(
        resting(&task(TaskState::Archived, Some(RunEnd::Changes))),
        TaskActivity::Archived
    );
    // A live turn wins over the resting status.
    let mut runs: Runs<()> = Runs::default();
    let t = task(TaskState::Active, Some(RunEnd::Changes));
    assert_eq!(status_of(&runs, &t).activity, TaskActivity::ToReview);
    runs.admit("c", "t", 1, ());
    assert_eq!(status_of(&runs, &t).activity, TaskActivity::Running);
}

#[test]
fn statuses_keep_their_wire_shape() {
    let status = CodeTaskStatus {
        task_id: "t".into(),
        activity: TaskActivity::Queued { position: 2 },
        last_run: None,
    };
    assert_eq!(
        serde_json::to_value(&status).unwrap(),
        serde_json::json!({"taskId": "t", "activity": {"kind": "queued", "position": 2}, "lastRun": null})
    );
    // A run kept before `changes` existed still reads.
    let run: LastRun =
        serde_json::from_value(serde_json::json!({"end": "changes", "at": "2026-12-16T10:00:00Z"}))
            .unwrap();
    assert_eq!(run.changes, None);
    assert_eq!((run.run_id, run.conversation_id), (None, None));
    assert_eq!(
        serde_json::to_value(TaskActivity::NeedsYou {
            reason: Waiting::Approval
        })
        .unwrap(),
        serde_json::json!({"kind": "needsYou", "reason": "approval"})
    );
    // A task saved before `lastRun` existed still reads.
    let mut value = serde_json::to_value(task(TaskState::Active, None)).unwrap();
    value.as_object_mut().unwrap().remove("lastRun");
    let read: CodeTask = serde_json::from_value(value).unwrap();
    assert_eq!(read.last_run, None);
}

/// A task with a PR in `state` whose CI is `ci`.
fn with_pr(mut t: CodeTask, state: super::super::PrState, ci: CiState) -> CodeTask {
    t.pr = Some(super::super::TaskPr {
        forge: super::super::Forge::Github,
        number: 3,
        url: String::new(),
        title: String::new(),
        state,
        checks: Vec::new(),
        ci,
        head: None,
        checked_at: Utc::now(),
    });
    t
}

#[test]
fn pull_requests_merges_and_orphans_rest_in_order() {
    use super::super::{MergeVia, Merged, PrState};
    let open = with_pr(
        task(TaskState::Active, Some(RunEnd::Changes)),
        PrState::Open,
        CiState::Failing,
    );
    // An open PR says more than "to review".
    assert_eq!(
        resting(&open),
        TaskActivity::PrOpen {
            ci: CiState::Failing
        }
    );
    // A failed run needs the user first.
    let failed = with_pr(
        task(TaskState::Active, Some(RunEnd::Failed)),
        PrState::Draft,
        CiState::Running,
    );
    assert!(matches!(resting(&failed), TaskActivity::NeedsYou { .. }));
    // A closed PR is no longer the task's status.
    let closed = with_pr(
        task(TaskState::Active, Some(RunEnd::Changes)),
        PrState::Closed,
        CiState::None,
    );
    assert_eq!(resting(&closed), TaskActivity::ToReview);
    let mut merged = open.clone();
    merged.merged = Some(Merged {
        at: Utc::now(),
        via: MergeVia::Forge,
        commit: "abc".into(),
        into: "main".into(),
        result: None,
    });
    assert_eq!(resting(&merged), TaskActivity::Merged);
    merged.state = TaskState::Archived;
    assert_eq!(resting(&merged), TaskActivity::Archived);
    assert_eq!(
        resting(&task(TaskState::Orphan, Some(RunEnd::Changes))),
        TaskActivity::Orphan
    );
    assert_eq!(
        serde_json::to_value(TaskActivity::PrOpen {
            ci: CiState::Passing
        })
        .unwrap(),
        serde_json::json!({"kind": "prOpen", "ci": "passing"})
    );
}

#[test]
fn the_limit_is_kept_in_its_range() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(load_settings(dir.path()).max_running, 3);
    assert_eq!(
        save_settings(
            dir.path(),
            TaskSettings {
                max_running: 0,
                ..TaskSettings::default()
            }
        )
        .unwrap()
        .max_running,
        1
    );
    assert_eq!(
        save_settings(
            dir.path(),
            TaskSettings {
                max_running: 50,
                ..TaskSettings::default()
            }
        )
        .unwrap()
        .max_running,
        10
    );
    assert_eq!(load_settings(dir.path()).max_running, 10);
}

#[test]
fn the_task_shell_settings_default_to_the_pinned_image_and_the_agents_network() {
    let dir = tempfile::tempdir().unwrap();
    let saved = load_settings(dir.path());
    assert!(!saved.ask_more_often);
    assert_eq!(saved.shell_network, ShellNetwork::FollowAgent);
    assert_eq!(saved.configured_image(), None);
    let wanted = TaskSettings {
        ask_more_often: true,
        shell_network: ShellNetwork::Always,
        shell_image: "  docker.io/library/rust:1  ".into(),
        ..TaskSettings::default()
    };
    let saved = save_settings(dir.path(), wanted).unwrap();
    assert!(saved.ask_more_often);
    assert_eq!(saved.shell_image, "docker.io/library/rust:1");
    assert_eq!(load_settings(dir.path()), saved);
    // A name Podman would read as an option is refused, and the saved one kept.
    let bad = TaskSettings {
        shell_image: "--privileged".into(),
        ..TaskSettings::default()
    };
    assert!(save_settings(dir.path(), bad).is_err());
    assert_eq!(
        load_settings(dir.path()).configured_image(),
        Some("docker.io/library/rust:1")
    );
}

/// Runs git in `repo` with a fixed identity, asserting it succeeds.
fn git_ok(repo: &Path, args: &[&str]) {
    let status = cortex_machines::task_shell::host_git_at(repo)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

/// A repository with one commit holding `a.txt` (two lines); returns that commit, the base.
fn repo_with_base(repo: &Path) -> String {
    git_ok(repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("a.txt"), "a\nb\n").unwrap();
    git_ok(repo, &["add", "."]);
    git_ok(repo, &["commit", "-qm", "one"]);
    git(repo, &["rev-parse", "HEAD"])
        .unwrap()
        .trim()
        .to_string()
}

#[test]
fn work_to_review_is_uncommitted_changes_or_commits_since_the_base() {
    if Command::new("git").arg("--version").output().is_err() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path();
    let git_ok = |args: &[&str]| git_ok(repo, args);
    let base = repo_with_base(repo);
    let mut t = task(TaskState::Active, None);
    t.worktree = repo.to_string_lossy().into_owned();
    t.base_commit = base.clone();
    assert!(!has_work(repo, &base));
    assert_eq!(run_end(false, &t), RunEnd::NoChanges);
    std::fs::write(repo.join("b.txt"), "new").unwrap();
    assert!(has_work(repo, &base), "an untracked file");
    assert_eq!(run_end(false, &t), RunEnd::Changes);
    assert_eq!(run_end(true, &t), RunEnd::Failed);
    git_ok(&["add", "."]);
    git_ok(&["commit", "-qm", "two"]);
    assert!(has_work(repo, &base), "a commit since the base");
}

#[test]
fn the_change_count_sums_commits_uncommitted_and_new_files() {
    if Command::new("git").arg("--version").output().is_err() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path();
    let base = repo_with_base(repo);
    let none = ChangeCount::default();
    assert_eq!(change_count(repo, &base), Some(none));
    // A committed change: one line replaced, one added.
    std::fs::write(repo.join("a.txt"), "a\nB\nc\n").unwrap();
    git_ok(repo, &["commit", "-qam", "two"]);
    // The same file changed again, uncommitted: still one file.
    std::fs::write(repo.join("a.txt"), "a\nB\nc\nd\n").unwrap();
    // A new file of three lines, the last unterminated, and a binary one.
    std::fs::write(repo.join("new file.txt"), "x\ny\nz").unwrap();
    std::fs::write(repo.join("blob.bin"), [0u8, 1, 2, 0]).unwrap();
    assert_eq!(
        change_count(repo, &base),
        Some(ChangeCount {
            files: 3,
            additions: 3 + 3,
            deletions: 1,
        })
    );
    // Nothing to count when the worktree or the base is gone.
    assert_eq!(change_count(&repo.join("missing"), &base), None);
    assert_eq!(
        change_count(repo, "0123456789abcdef0123456789abcdef01234567"),
        None
    );
}

#[test]
fn a_status_carries_the_last_run() {
    let runs: Runs<()> = Runs::default();
    let mut t = task(TaskState::Active, Some(RunEnd::Changes));
    let changes = ChangeCount {
        files: 2,
        additions: 12,
        deletions: 3,
    };
    t.last_run.as_mut().unwrap().changes = Some(changes);
    let last = t.last_run.as_mut().unwrap();
    last.conversation_id = Some("c".into());
    last.run_id = Some("first".into());
    last.limit = Some(crate::chat::store::TurnLimit::Time);
    let status = status_of(&runs, &t);
    let payload = serde_json::to_value(&status).unwrap();
    assert_eq!(payload["lastRun"]["runId"], "first");
    assert_eq!(payload["lastRun"]["conversationId"], "c");
    let next = t.last_run.as_mut().unwrap();
    next.run_id = Some("second".into());
    next.limit = None;
    assert_ne!(status.last_run, status_of(&runs, &t).last_run);
    assert_eq!(status.last_run.and_then(|r| r.changes), Some(changes));
    assert_eq!(
        serde_json::to_value(changes).unwrap(),
        serde_json::json!({"files": 2, "additions": 12, "deletions": 3})
    );
}

#[test]
fn a_task_needs_the_user_until_its_last_open_card_is_answered() {
    // The parallel demo: two edits asked at once, and another call ending beside them, left
    // the task "Working" while both cards waited (change `parallel-work-clarity`).
    let mut runs: Runs<()> = Runs::default();
    assert_eq!(runs.admit("c", "t", 3, ()), Some(()));
    let approval = Some(TaskActivity::NeedsYou {
        reason: Waiting::Approval,
    });
    assert_eq!(
        runs.observe("c", Signal::Waiting(Waiting::Approval)),
        Some("t".into())
    );
    // The second card changes nothing the badge shows.
    assert_eq!(runs.observe("c", Signal::Waiting(Waiting::Approval)), None);
    // Another call of the same step ends: the cards still wait.
    assert_eq!(feed(&mut runs, &tool_end("c")), None);
    assert_eq!(runs.live("t"), approval);
    // One answered, one left.
    assert_eq!(runs.observe("c", Signal::Resumed), None);
    assert_eq!(runs.live("t"), approval);
    assert_eq!(runs.observe("c", Signal::Resumed), Some("t".into()));
    assert_eq!(runs.live("t"), Some(TaskActivity::Running));
    // An answer with no card open does not go below zero.
    assert_eq!(runs.observe("c", Signal::Resumed), None);
    assert_eq!(
        runs.observe("c", Signal::Waiting(Waiting::Approval)),
        Some("t".into())
    );
    assert_eq!(runs.live("t"), approval);
}

#[test]
fn an_approval_comes_before_a_question_and_both_clear_on_a_new_turn() {
    let mut runs: Runs<()> = Runs::default();
    assert_eq!(runs.admit("c", "t", 3, ()), Some(()));
    feed(&mut runs, &question("c"));
    runs.observe("c", Signal::Waiting(Waiting::Approval));
    assert_eq!(
        runs.live("t"),
        Some(TaskActivity::NeedsYou {
            reason: Waiting::Approval
        })
    );
    runs.observe("c", Signal::Resumed);
    assert_eq!(
        runs.live("t"),
        Some(TaskActivity::NeedsYou {
            reason: Waiting::Question
        })
    );
    runs.observe("c", Signal::Waiting(Waiting::Approval));
    assert_eq!(feed(&mut runs, &started("c")), Some("t".into()));
    assert_eq!(runs.live("t"), Some(TaskActivity::Running));
}
