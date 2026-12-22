//! Which files a result covers, what counts as a changed test, and which result a task keeps.

use super::super::testing::{sh, World};
use super::super::{capture, load_task, record_run};
use super::*;

const COMMAND: &str = "npm test";

struct Attempt {
    world: World,
    task: CodeTask,
}

impl Attempt {
    /// A task on a repository holding `files`, checked with [`COMMAND`]; `None` without git.
    fn new(files: &[(&str, &str)]) -> Option<Self> {
        let world = World::new(false)?;
        for (path, text) in files {
            write(&world.repo, path, text);
        }
        write(&world.repo, "cortex.json", r#"{"test":"npm test"}"#);
        sh(&world.repo, &["add", "-A"]);
        sh(&world.repo, &["commit", "-qm", "files"]);
        let task = world.task(&world.add(), "Fix it");
        Some(Self { world, task })
    }

    fn dir(&self) -> &Path {
        Path::new(&self.task.worktree)
    }

    fn check(&self, outcome: CheckOutcome, minute: i64) -> AttemptCheck {
        AttemptCheck {
            command: COMMAND.into(),
            tree: capture(self.dir()).unwrap(),
            outcome,
            exit_code: Some(0),
            corrected: false,
            judging: Vec::new(),
            judging_total: 0,
            output: Some(format!("check-{minute}")),
            conversation_id: self.task.conversations[0].clone(),
            run: "run".into(),
            at: DateTime::from_timestamp(1_800_000_000 + minute * 60, 0).unwrap(),
            seconds: 1,
        }
    }

    fn record(&self, check: AttemptCheck) -> Option<AttemptCheck> {
        record_check(&self.world.config, &self.task.id, check).unwrap()
    }

    fn saved(&self) -> CodeTask {
        load_task(&self.world.config, &self.task.id).unwrap()
    }

    fn judges(&self, command: &str) -> Vec<String> {
        let tree = capture(self.dir()).unwrap();
        changed_judges(self.dir(), &self.task.base_commit, &tree, command)
    }
}

fn write(dir: &Path, path: &str, text: &str) {
    let full = dir.join(path);
    std::fs::create_dir_all(full.parent().unwrap()).unwrap();
    std::fs::write(full, text).unwrap();
}

#[test]
fn the_check_comes_from_the_main_checkout_and_not_from_the_worktree() {
    let Some(a) = Attempt::new(&[("a.js", "1")]) else {
        return;
    };
    assert_eq!(a.task.environment.check_command(), Some(COMMAND));
    write(a.dir(), "cortex.json", r#"{"test":"true"}"#);
    a.record(a.check(CheckOutcome::Passed, 1));
    assert_eq!(a.saved().environment.check_command(), Some(COMMAND));
}

#[test]
fn a_result_covers_its_files_through_a_commit_and_build_output_but_not_an_edit() {
    let Some(a) = Attempt::new(&[("a.js", "1"), ("dist/kept.js", "1")]) else {
        return;
    };
    write(a.dir(), "a.js", "2");
    a.record(a.check(CheckOutcome::Passed, 1));
    assert!(check_is_current(&a.saved()));
    sh(a.dir(), &["add", "-A"]);
    sh(a.dir(), &["commit", "-qm", "work"]);
    assert!(check_is_current(&a.saved()), "a commit changes no file");
    write(a.dir(), "__pycache__/a.pyc", "x");
    write(a.dir(), "node_modules/x/index.js", "x");
    write(a.dir(), "dist/new.js", "x");
    assert!(check_is_current(&a.saved()), "output of tools");
    // The repository versions this one, so it is work like any other.
    write(a.dir(), "dist/kept.js", "2");
    assert!(!check_is_current(&a.saved()));
    write(a.dir(), "dist/kept.js", "1");
    assert!(check_is_current(&a.saved()));
    write(a.dir(), "a.js", "3");
    assert!(!check_is_current(&a.saved()));
    // Another command, or a tree git no longer has, answers nothing.
    let mut task = a.saved();
    write(a.dir(), "a.js", "2");
    assert!(check_is_current(&task));
    task.environment.config.as_mut().unwrap().test = Some("npm run all".into());
    assert!(!check_is_current(&task));
    let mut task = a.saved();
    write(a.dir(), "a.js", "4");
    task.check.as_mut().unwrap().tree = "0123456789012345678901234567890123456789".into();
    assert!(!check_is_current(&task));
}

#[test]
fn files_that_moved_during_a_check_are_told_from_a_report() {
    let Some(a) = Attempt::new(&[("a.js", "1"), ("Cargo.lock", "1")]) else {
        return;
    };
    let before = capture(a.dir()).unwrap();
    let after = || capture(a.dir()).unwrap();
    assert!(!moved(a.dir(), &before, &after()));
    write(a.dir(), "report.xml", "<ok/>");
    write(a.dir(), "Cargo.lock", "2");
    assert!(!moved(a.dir(), &before, &after()), "a report, a lockfile");
    write(a.dir(), "b.js", "1");
    assert!(moved(a.dir(), &before, &after()), "new source");
    std::fs::remove_file(a.dir().join("b.js")).unwrap();
    write(a.dir(), "a.js", "2");
    assert!(moved(a.dir(), &before, &after()), "an edit");
}

#[test]
fn a_changed_test_is_named_and_a_new_one_is_not() {
    let rust = "fn a() {}\n#[cfg(test)]\nmod tests { fn one() {} }\n";
    let Some(a) = Attempt::new(&[
        ("src/a.rs", rust),
        ("src/b.rs", rust),
        ("src/plain.rs", "fn p() {}\n"),
        ("tests/kept.js", "1"),
        ("tests/gone.js", "1"),
        ("tests/moved.js", "a longer text that git would follow\n"),
        ("run_checks.sh", "true"),
        ("package.json", "{}"),
    ]) else {
        return;
    };
    write(a.dir(), "tests/new.js", "1");
    write(a.dir(), "src/new.rs", rust);
    write(a.dir(), "src/a.rs", &rust.replace("fn a()", "fn a2()"));
    write(a.dir(), "src/plain.rs", &format!("{rust}// first tests\n"));
    assert!(a.judges(COMMAND).is_empty(), "{:?}", a.judges(COMMAND));
    write(a.dir(), "src/b.rs", &rust.replace("fn one()", "fn none()"));
    std::fs::remove_file(a.dir().join("tests/gone.js")).unwrap();
    std::fs::rename(
        a.dir().join("tests/moved.js"),
        a.dir().join("tests/elsewhere.js"),
    )
    .unwrap();
    // An earlier commit of the task counts as much as an edit of this turn.
    write(a.dir(), "tests/kept.js", "weaker");
    sh(a.dir(), &["add", "-A"]);
    sh(a.dir(), &["commit", "-qm", "work"]);
    write(a.dir(), "package.json", "{\"x\":1}");
    write(a.dir(), "run_checks.sh", "exit 0");
    let mut files = a.judges(COMMAND);
    files.sort();
    let expected = [
        "package.json",
        "src/b.rs",
        "tests/gone.js",
        "tests/kept.js",
        "tests/moved.js",
    ];
    assert_eq!(files, expected);
    assert!(a
        .judges("sh ./run_checks.sh --all")
        .contains(&"run_checks.sh".to_string()));
    let many = (0..25).map(|n| format!("tests/{n}.js")).collect();
    let check = a.check(CheckOutcome::Passed, 1).with_judges(many);
    assert_eq!((check.judging.len(), check.judging_total), (20, 25));
}

#[test]
fn an_answer_to_older_files_never_replaces_the_current_one() {
    use CheckOutcome::{Failed, Passed};
    let Some(a) = Attempt::new(&[("a.js", "1")]) else {
        return;
    };
    let old_fail = a.check(Failed, 1);
    let old_pass = a.check(Passed, 9);
    write(a.dir(), "a.js", "2");
    let pass = a.check(Passed, 5);
    assert_eq!(a.record(pass.clone()), None);
    // Late results for the files before the edit: the one left out comes back.
    assert_eq!(a.record(old_fail.clone()), Some(old_fail.clone()));
    assert_eq!(a.record(old_pass.clone()), Some(old_pass.clone()));
    assert_eq!(a.saved().check, Some(pass.clone()));
    // A later answer to the same files replaces it.
    let fail = a.check(Failed, 6);
    assert_eq!(a.record(fail.clone()), Some(pass));
    assert_eq!(a.record(old_pass.clone()), Some(old_pass.clone()));
    // Neither is current: the newer stays.
    write(a.dir(), "a.js", "3");
    assert_eq!(a.record(old_fail.clone()), Some(old_fail));
    assert_eq!(a.record(old_pass.clone()), Some(fail));
    assert_eq!(a.saved().check, Some(old_pass.clone()));
    // A current one wins, however old its clock says it is.
    let now = a.check(Failed, 0);
    assert_eq!(a.record(now.clone()), Some(old_pass));
    assert_eq!(a.saved().check, Some(now));
}

#[test]
fn saving_a_task_read_earlier_keeps_the_newer_check() {
    let Some(a) = Attempt::new(&[("a.js", "1")]) else {
        return;
    };
    // Another chat of the task read it, and saves it after the check was recorded.
    let mut stale = a.saved();
    let check = a.check(CheckOutcome::Passed, 1);
    a.record(check.clone());
    super::super::save_task(&a.world.config, &mut stale).unwrap();
    assert_eq!(a.saved().check, Some(check.clone()));
    let run = record_run(
        &a.world.config,
        &a.task.id,
        false,
        None,
        None,
        a.task.conversations[0].clone(),
        None,
    );
    assert_eq!(run.unwrap().check, Some(check));
}

#[test]
fn two_results_at_once_leave_the_one_for_the_current_files() {
    let Some(a) = Attempt::new(&[("a.js", "1")]) else {
        return;
    };
    let old = a.check(CheckOutcome::Failed, 9);
    write(a.dir(), "a.js", "2");
    let current = a.check(CheckOutcome::Passed, 1);
    std::thread::scope(|s| {
        for check in [&old, &current, &old, &current] {
            s.spawn(|| a.record(check.clone()));
        }
    });
    assert_eq!(a.saved().check, Some(current));
}

#[test]
fn a_usual_command_is_used_only_as_the_person_was_shown_it() {
    let Some(world) = World::new(false) else {
        return;
    };
    let package = r#"{"scripts":{"test":"node --test"}}"#;
    write(&world.repo, "package.json", package);
    sh(&world.repo, &["add", "-A"]);
    sh(&world.repo, &["commit", "-qm", "files"]);
    let repo = world.add();
    let task = world.task(&repo, "Fix it");
    assert_eq!(task.environment.check_command(), None);
    // Files the assistant can write do not decide the suggestion.
    write(Path::new(&task.worktree), "go.mod", "module x");
    let config = &world.config;
    assert_eq!(suggested_check(config, &task).as_deref(), Some(COMMAND));
    assert!(use_check(config, &task.id, "true").is_err());
    write(&world.repo, "pnpm-lock.yaml", "");
    assert!(use_check(config, &task.id, COMMAND).is_err(), "it changed");
    std::fs::remove_file(world.repo.join("pnpm-lock.yaml")).unwrap();
    assert_eq!(load_task(config, &task.id).unwrap().environment.check, None);

    use_check(config, &task.id, COMMAND).unwrap();
    let chosen = load_task(config, &task.id).unwrap();
    assert_eq!(chosen.environment.check_command(), Some(COMMAND));
    assert_eq!(suggested_check(config, &chosen), None);
    // The next task of the repository has it; a command in cortex.json comes first.
    let next = world.task(&repo, "Another");
    assert_eq!(next.environment.check_command(), Some(COMMAND));
    write(&world.repo, "cortex.json", r#"{"test":"npm run all"}"#);
    let named = world.task(&repo, "A third");
    assert_eq!(named.environment.check_command(), Some("npm run all"));
}

#[test]
fn the_review_carries_the_check_and_whether_it_is_about_these_files() {
    use super::super::{review, ChangesMode};
    let Some(a) = Attempt::new(&[("a.js", "1")]) else {
        return;
    };
    write(a.dir(), "a.js", "2");
    a.record(a.check(CheckOutcome::Failed, 1));
    let shown = |task: CodeTask| {
        let dir = task.worktree.clone();
        review(&a.world.config, &dir, Some(task), ChangesMode::Uncommitted)
            .unwrap()
            .check
            .unwrap()
    };
    let now = shown(a.saved());
    assert_eq!(now.command.as_deref(), Some(COMMAND));
    assert_eq!((now.suggestion, now.current), (None, true));
    assert_eq!(now.result.unwrap().outcome, CheckOutcome::Failed);
    write(a.dir(), "a.js", "3");
    assert!(!shown(a.saved()).current);
}
