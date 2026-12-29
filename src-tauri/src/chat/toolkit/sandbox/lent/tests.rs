use std::time::Duration;

use serde_json::{json, Value};

use super::super::{languages, run_in, workspace};
use super::*;
use crate::chat::workbench::Bench;

const CHAT: &str = "c1";

fn given(files: &[(&str, &str)]) -> Attachments {
    Attachments {
        files: files
            .iter()
            .map(|(name, text)| (name.to_string(), text.to_string()))
            .collect(),
        left_out: Vec::new(),
    }
}

fn put(dir: &Path, run: &str, attached: &Attachments) -> Lent {
    Lent::put(dir, CHAT, run, "sh", "true", attached).unwrap()
}

/// Everything in the workspace, from it.
fn there(dir: &Path) -> Vec<String> {
    let root = workspace(dir, CHAT).unwrap();
    let mut found: Vec<String> = walkdir::WalkDir::new(&root)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.path() != root)
        .map(|entry| {
            let path = entry.path().strip_prefix(&root).unwrap();
            path.to_string_lossy().into_owned()
        })
        .collect();
    found.sort();
    found
}

fn records(dir: &Path) -> usize {
    Records::of(dir).all().len()
}

/// What `lent` put there as an app that was killed leaves it: the files and the record, and
/// nobody who holds it. A process that another test starts at that moment has a copy of the lock
/// until its program begins, so this waits until the lock is free.
fn killed(mut lent: Lent) {
    lent.held = None;
    File::open(&lent.path).unwrap().lock_shared().unwrap();
    std::mem::forget(lent);
}

#[test]
fn what_a_run_was_given_goes_with_it_and_what_it_made_stays() {
    let dir = tempfile::tempdir().unwrap();
    let lent = put(
        dir.path(),
        "r1",
        &given(&[("a.csv", "1;2\n"), ("b.txt", "b")]),
    );
    assert_eq!(
        there(dir.path()),
        [
            ".cell-r1.sh",
            "attachments",
            "attachments/a.csv",
            "attachments/b.txt"
        ]
    );
    let root = workspace(dir.path(), CHAT).unwrap();
    let text = std::fs::read_to_string(root.join("attachments/a.csv")).unwrap();
    assert_eq!(text, "1;2\n");
    std::fs::write(root.join("attachments/sum.csv"), "3").unwrap();
    std::fs::write(root.join("chart.png"), "x").unwrap();
    drop(lent);
    assert_eq!(
        there(dir.path()),
        ["attachments", "attachments/sum.csv", "chart.png"]
    );
    assert_eq!(records(dir.path()), 0);
}

#[test]
fn a_file_that_a_program_made_is_not_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let root = workspace(dir.path(), CHAT).unwrap();
    std::fs::create_dir_all(root.join(ATTACHED)).unwrap();
    std::fs::write(root.join("attachments/a.csv"), "the program's").unwrap();
    let lent = put(
        dir.path(),
        "r1",
        &given(&[("a.csv", "attached"), ("b.csv", "b")]),
    );
    assert_eq!(
        (&lent.attached[..], &lent.left_out[..]),
        (&["b.csv".to_string()][..], &["a.csv".to_string()][..])
    );
    drop(lent);
    let text = std::fs::read_to_string(root.join("attachments/a.csv")).unwrap();
    assert_eq!(text, "the program's");
    assert_eq!(there(dir.path()), ["attachments", "attachments/a.csv"]);
}

/// Two programs of one step share the files; the first to end does not take them away.
#[test]
fn the_files_stay_until_the_last_program_ends() {
    let dir = tempfile::tempdir().unwrap();
    let files = given(&[("a.csv", "1")]);
    let (first, second) = (put(dir.path(), "r1", &files), put(dir.path(), "r2", &files));
    assert_eq!(second.attached, ["a.csv"]);
    drop(first);
    assert_eq!(
        there(dir.path()),
        [".cell-r2.sh", "attachments", "attachments/a.csv"]
    );
    drop(second);
    assert!(there(dir.path()).is_empty());
}

#[test]
fn what_a_killed_app_left_goes_when_cortex_starts() {
    let dir = tempfile::tempdir().unwrap();
    killed(put(dir.path(), "r1", &given(&[("IRS.txt", "private")])));
    let root = workspace(dir.path(), CHAT).unwrap();
    std::fs::write(root.join("attachments/made.csv"), "3").unwrap();
    // An earlier version kept no record.
    std::fs::write(root.join(".cell.py"), "print(1)").unwrap();
    assert_eq!(records(dir.path()), 1);
    clear_what_was_left(dir.path());
    assert_eq!(there(dir.path()), ["attachments", "attachments/made.csv"]);
    assert_eq!(records(dir.path()), 0);
}

#[test]
fn what_a_killed_app_left_goes_before_the_next_program() {
    let dir = tempfile::tempdir().unwrap();
    killed(put(
        dir.path(),
        "r1",
        &given(&[("old.csv", "private"), ("a.csv", "old")]),
    ));
    let lent = put(dir.path(), "r2", &given(&[("a.csv", "new")]));
    assert_eq!(
        there(dir.path()),
        [".cell-r2.sh", "attachments", "attachments/a.csv"]
    );
    let root = workspace(dir.path(), CHAT).unwrap();
    let text = std::fs::read_to_string(root.join("attachments/a.csv")).unwrap();
    assert_eq!(text, "new");
    drop(lent);
    assert!(there(dir.path()).is_empty());
}

/// Another Cortex can start while a program runs: the command line uses the same data.
#[test]
fn a_program_that_runs_keeps_its_files_when_another_cortex_starts() {
    let dir = tempfile::tempdir().unwrap();
    killed(put(dir.path(), "r1", &given(&[("old.csv", "1")])));
    let lent = put(dir.path(), "r2", &given(&[("a.csv", "1")]));
    clear_what_was_left(dir.path());
    assert_eq!(
        there(dir.path()),
        [".cell-r2.sh", "attachments", "attachments/a.csv"]
    );
    drop(lent);
}

/// Cut off while it wrote the record, or with its chat gone since: no record stays for ever.
#[test]
fn a_record_that_says_nothing_goes_too() {
    let dir = tempfile::tempdir().unwrap();
    killed(put(dir.path(), "r1", &given(&[("a.csv", "1")])));
    std::fs::remove_dir_all(workspace(dir.path(), CHAT).unwrap()).unwrap();
    std::fs::write(Records::of(dir.path()).0.join("c2.r9.json"), "{\"prog").unwrap();
    std::fs::create_dir_all(workspace(dir.path(), "c2").unwrap()).unwrap();
    clear_what_was_left(dir.path());
    assert_eq!(records(dir.path()), 0);
}

/// The record is not encrypted, so it does not say what the files are called.
#[test]
fn the_record_does_not_name_the_files() {
    let dir = tempfile::tempdir().unwrap();
    let lent = put(
        dir.path(),
        "r1",
        &given(&[("IRS Maria.pdf.txt", "private")]),
    );
    let text = std::fs::read_to_string(&lent.path).unwrap();
    assert!(
        text.contains(".cell-r1.sh") && !text.contains("Maria"),
        "{text}"
    );
}

#[tokio::test]
async fn a_program_reads_what_was_attached_and_the_report_says_so() {
    if !languages().contains(&"bash") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut attached = given(&[("data 1.csv", "a\nb\nc\n")]);
    attached.left_out.push("large.csv".into());
    let code = "wc -l < 'attachments/data 1.csv'; echo x > made.txt";
    let args = json!({ "language": "bash", "code": code });
    let out = run_in(
        &Bench::default(),
        dir.path(),
        CHAT,
        &args,
        None,
        false,
        &attached,
    )
    .await;
    assert!(!out.is_error, "{}", out.text);
    let report: Value = serde_json::from_str(&out.text).unwrap();
    assert_eq!(report["stdout"].as_str().unwrap().trim(), "3");
    assert_eq!(report["attachments"], json!(["data 1.csv"]));
    assert_eq!(report["attachments_not_given"], json!(["large.csv"]));
    // What the program made, and not what it was given.
    let files = report["files"].as_array().unwrap();
    assert_eq!((files.len(), &files[0]["name"]), (1, &json!("made.txt")));
    assert_eq!(there(dir.path()), ["made.txt"]);
}

/// Stop drops the run where it is.
#[tokio::test]
async fn a_stopped_program_leaves_no_attached_file() {
    if !languages().contains(&"bash") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let attached = given(&[("a.csv", "1")]);
    let (bench, args) = (
        Bench::default(),
        json!({ "language": "bash", "code": "touch started\nsleep 20" }),
    );
    let started = workspace(dir.path(), CHAT).unwrap().join("started");
    tokio::select! {
        out = run_in(&bench, dir.path(), CHAT, &args, None, false, &attached) => {
            panic!("it ended: {}", out.text)
        }
        () = async {
            while !started.exists() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            // While it runs, the file is there and is not among what the chat made.
            assert!(there(dir.path()).contains(&"attachments/a.csv".to_string()));
            let made = crate::chat::outputs::for_conversation(dir.path(), CHAT);
            assert!(made.iter().all(|output| output.title != "a.csv"));
        } => {}
    }
    assert_eq!(there(dir.path()), ["started"]);
}

/// With "Encrypt data on this computer" on, the copies are plain while they are there, so what a
/// killed app left is the reason for all this.
#[test]
fn with_encryption_on_nothing_plain_is_left() {
    let dir = tempfile::tempdir().unwrap();
    crate::chat::at_rest::enable_with(dir.path(), [7; 32]).unwrap();
    killed(put(
        dir.path(),
        "r1",
        &given(&[("IRS.txt", "tax number 123")]),
    ));
    let root = workspace(dir.path(), CHAT).unwrap();
    let plain = std::fs::read(root.join("attachments/IRS.txt")).unwrap();
    assert_eq!(plain, b"tax number 123", "a program can read it");
    clear_what_was_left(dir.path());
    let holds = |path: &Path| {
        std::fs::read(path).is_ok_and(|bytes| bytes.windows(10).any(|part| part == b"tax number"))
    };
    let left: Vec<_> = walkdir::WalkDir::new(dir.path())
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file() && holds(entry.path()))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    crate::chat::at_rest::disable_files(dir.path()).unwrap();
}
