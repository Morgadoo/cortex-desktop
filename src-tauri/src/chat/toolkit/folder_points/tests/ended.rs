//! The app ended at every moment of saving and of going back.

use super::*;
use std::process::Command;

/// The test `name` of this file, as its program knows it.
fn path(name: &str) -> String {
    format!("{}::{name}", module_path!().split_once("::").unwrap().1)
}

/// Runs the test `name` in a program of its own that ends at the moment `at`; whether it came so
/// far.
fn ended(name: &str, base: &Path, at: usize) -> bool {
    let run = Command::new(std::env::current_exe().unwrap())
        .args([
            path(name).as_str(),
            "--exact",
            "--ignored",
            "--test-threads=1",
        ])
        .env("CORTEX_ENDS_AT", at.to_string())
        .env("CORTEX_ENDS_IN", base)
        .output()
        .unwrap();
    match run.status.code() {
        Some(77) => true,
        Some(0) => false,
        _ => panic!("{}", String::from_utf8_lossy(&run.stdout)),
    }
}

fn given() -> Here {
    Here::at(Path::new(&std::env::var_os("CORTEX_ENDS_IN").unwrap()))
}

fn fill(here: &Here) {
    for name in ["edited", "sub/gone", "old", "one", "two"] {
        here.write(name, &format!("{name} at first"));
    }
}

fn change(here: &Here) {
    here.write("edited", "edited by the chat");
    std::fs::remove_dir_all(here.path("sub")).unwrap();
    std::fs::rename(here.path("old"), here.path("new")).unwrap();
    for (from, to) in [("one", "aside"), ("two", "one"), ("aside", "two")] {
        std::fs::rename(here.path(from), here.path(to)).unwrap();
    }
    here.write("made/deep", "made by the chat");
}

#[test]
#[ignore = "run by saving_ended_at_any_moment"]
fn saves() {
    let here = given();
    let request = here.request("chat", 1);
    let folder = here.folder();
    request.before_change(&folder, Path::new("edited")).unwrap();
    request.before_command(&folder).unwrap();
    request.end();
}

/// Saving writes nothing in the person's folder, and what it leaves in the data folder is read
/// after it: the next request is saved, and goes back.
#[test]
fn saving_ended_at_any_moment() {
    for at in 1.. {
        let here = Here::new();
        fill(&here);
        let was = here.all();
        let more = ended("saves", &here.base, at);
        assert_eq!(here.all(), was, "at {at}");
        here.command("chat", 2, || change(&here));
        let n = here.records().last().unwrap().n;
        here.back("chat", n);
        assert_eq!(here.all(), was, "at {at}");
        if !more {
            assert!(at > 20, "{at}");
            return;
        }
    }
}

#[test]
#[ignore = "run by going_back_ended_at_any_moment"]
fn goes_back() {
    given().back("chat", 1);
}

/// Each file is then as it was before going back or as it is after it, whole and under one of its
/// names. Going back again finishes it, and nothing that was there only meanwhile stays.
#[test]
fn going_back_ended_at_any_moment() {
    for at in 1.. {
        let here = Here::new();
        fill(&here);
        let first = here.all();
        here.command("chat", 1, || change(&here));
        here.write("mine", "by the person");
        let changed = here.all();
        let more = ended("goes_back", &here.base, at);
        let whole: HashSet<_> = first.values().chain(changed.values()).collect();
        let now = here.all();
        for (path, what) in &now {
            let ours = path.to_string_lossy().contains(".cortex-");
            assert!(ours || whole.contains(what), "at {at}: {path:?} is {what}");
        }
        let texts: Vec<_> = now.values().map(|what| &what[9..]).collect();
        for name in ["old", "one", "two"] {
            let text = format!("{name} at first");
            let times = texts.iter().filter(|is| **is == text).count();
            assert_eq!(times, 1, "at {at}: {name}");
        }
        let done = here.back("chat", 1);
        assert!(done.not_done.is_empty(), "at {at}: {:?}", done.not_done);
        let mut expected = first.clone();
        expected.insert("mine".into(), changed[Path::new("mine")].clone());
        assert_eq!(here.all(), expected, "at {at}");
        // And all of it can be undone.
        let back = here.records().iter().find(|r| r.n > 1).map(|r| r.n);
        if let Some(n) = back {
            here.back("chat", n);
            assert_eq!(here.all(), changed, "at {at}");
        }
        if !more {
            assert!(at > 20, "{at}");
            return;
        }
    }
}

#[test]
#[ignore = "run by a_disk_that_fills_while_going_back_changes_nothing"]
fn fails_to_go_back() {
    let here = given();
    let every = here.sure("chat", 1);
    let told = here.back_at("chat", 1, &every);
    assert!(told.is_err(), "{told:?}");
}

/// Writing the new files fails in the middle of one, as on a full disk: here a file may only have
/// 512 KB in that program.
#[test]
fn a_disk_that_fills_while_going_back_changes_nothing() {
    let here = Here::new();
    let long = "at first ".repeat(100_000);
    for name in ["a", "b"] {
        here.write(name, name);
    }
    here.write("long", &long);
    here.command("chat", 1, || {
        for name in ["a", "b", "long"] {
            here.write(name, "changed");
        }
        here.write("made", "changed");
    });
    let changed = here.all();
    let run = Command::new("bash")
        .args(["-c", "ulimit -f 512; trap '' XFSZ; exec \"$@\"", "bash"])
        .arg(std::env::current_exe().unwrap())
        .arg(path("fails_to_go_back"))
        .args(["--exact", "--ignored", "--test-threads=1"])
        .env("CORTEX_ENDS_IN", &here.base)
        .output()
        .unwrap();
    let told = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success() && told.contains("1 passed"), "{told}");
    assert_eq!(here.all(), changed);
    here.back("chat", 1);
    assert_eq!(here.text("long").unwrap(), long);
    assert!(here.text("made").is_none());
}

/// Ended while the chat still worked: nobody knows whose the last changes are.
#[test]
fn a_request_that_never_ended_is_not_sure_of_anything() {
    let here = Here::new();
    fill(&here);
    let first = here.all();
    let request = here.request("chat", 1);
    request.before_command(&here.folder()).unwrap();
    change(&here);
    drop(request);
    let changed = here.all();
    let plan = here.plan("chat", 1);
    let doubts: Vec<_> = plan.lines.iter().map(|line| line.doubt.clone()).collect();
    assert!(doubts.len() > 5);
    assert!(doubts.iter().all(|doubt| *doubt == Some(Doubt::NotKnown)));
    here.back("chat", 1);
    assert_eq!(here.all(), changed, "nothing is picked");
    let every = plan.lines.into_iter().map(|line| line.place.0).collect();
    here.back_at("chat", 1, &every).unwrap();
    assert_eq!(here.all(), first);
}

/// The person does not wait: there is no picture for the rest of the request, files are still
/// saved one by one, and going back says that something is not known.
#[test]
fn a_picture_the_person_skips_is_none() {
    let here = Here::new();
    here.write("a", "0");
    let request = here.request("chat", 1);
    request.skip();
    let told = request.before_command(&here.folder());
    assert_eq!(told, Err(NotSaved::Skipped));
    assert_eq!(request.before_command(&here.folder()), told);
    request
        .before_change(&here.folder(), Path::new("a"))
        .unwrap();
    request.end();
    assert!(here.plan("chat", 1).unseen);
}

#[test]
fn a_picture_that_takes_long_says_so_and_when_it_is_over() {
    let here = Here::new();
    here.write("a", "0");
    let said = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let heard = said.clone();
    let slow = std::sync::Once::new();
    let request = Request::new(
        here.data(),
        Vec::new(),
        "chat".into(),
        1,
        here.settings,
        Box::new(move || {
            slow.call_once(|| std::thread::sleep(std::time::Duration::from_millis(1300)));
            false
        }),
    );
    let request = request.telling(Box::new(move |saving| heard.lock().unwrap().push(saving)));
    request.before_command(&here.folder()).unwrap();
    assert_eq!(*said.lock().unwrap(), [true, false]);
}
