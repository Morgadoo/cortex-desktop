use std::os::unix::fs::{symlink, MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::super::*;
use crate::chat::workbench;
use crate::support::folder::testing::before_opening;

/// The app's data, and beside it a folder with a file that is not the app's.
struct Places {
    _base: tempfile::TempDir,
    data: PathBuf,
    outside: PathBuf,
}

fn places() -> Places {
    let base = tempfile::tempdir().unwrap();
    let (data, outside) = (base.path().join("data"), base.path().join("outside"));
    for dir in [&data, &outside] {
        std::fs::create_dir(dir).unwrap();
    }
    std::fs::write(outside.join("theirs"), "theirs").unwrap();
    Places {
        _base: base,
        data,
        outside,
    }
}

impl Places {
    /// The chat's workspace, there already.
    fn workspace(&self) -> PathBuf {
        let dir = workspace(&self.data, "c1").unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn outside_is_as_it_was(&self) {
        let found: Vec<_> = std::fs::read_dir(&self.outside)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(found, ["theirs"]);
        assert_eq!(
            std::fs::read_to_string(self.outside.join("theirs")).unwrap(),
            "theirs"
        );
    }
}

/// Runs a program in each language here, twice: where the name that programs had in earlier
/// versions is a link to a file that is not the workspace's, and where it is a second name of
/// one that is.
async fn programs_run_in_their_workspace(places: &Places, bench: &Bench) {
    let dir = places.workspace();
    for (language, ext, code) in [
        ("python", "py", "print('ran', 6 * 7)"),
        ("javascript", "js", "console.log('ran', 6 * 7)"),
        ("bash", "sh", "echo ran $((6 * 7))"),
    ] {
        if !languages().contains(&language) {
            continue;
        }
        let (cell, kept) = (dir.join(format!(".cell.{ext}")), dir.join("kept"));
        std::fs::write(&kept, "kept").unwrap();
        for second_name in [false, true] {
            if second_name {
                std::fs::hard_link(&kept, &cell).unwrap();
            } else {
                symlink(places.outside.join("theirs"), &cell).unwrap();
            }
            let out = run(
                bench,
                &places.data,
                "c1",
                &json!({ "language": language, "code": code }),
            )
            .await;
            assert!(!out.is_error, "{language}: {}", out.text);
            let report: Value = serde_json::from_str(&out.text).unwrap();
            assert_eq!(report["stdout"], "ran 42\n", "{language}");
            assert!(cell.symlink_metadata().is_err(), "{language} leaves none");
            let left: Vec<_> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .filter(|name| name.to_string_lossy().starts_with(".cell-"))
                .collect();
            assert!(left.is_empty(), "{language} leaves {left:?}");
            places.outside_is_as_it_was();
            assert_eq!(std::fs::read_to_string(&kept).unwrap(), "kept");
        }
    }
}

#[tokio::test]
async fn a_program_is_a_new_file_of_its_workspace() {
    let places = places();
    programs_run_in_their_workspace(&places, &Bench::default()).await;
}

#[test]
fn a_program_is_a_new_file_of_its_workspace_with_encryption_on() {
    if !crate::chat::audit::isolated("a_program_is_a_new_file_of_its_workspace_with_encryption_on")
    {
        return;
    }
    let places = places();
    // The app can reach its data through a link, and encryption goes by that name.
    let named = places.outside.with_file_name("named");
    symlink(&places.data, &named).unwrap();
    crate::chat::at_rest::enable_with(&named, [5u8; 32]).unwrap();
    let places = Places {
        data: named,
        ..places
    };
    tauri::async_runtime::block_on(programs_run_in_their_workspace(&places, &Bench::default()));
    // Everything else the app writes is sealed: the workspace is what runs can read.
    let files = Workspace::open(&places.data, "c1").unwrap();
    files.save("images/a.png", b"picture").unwrap();
    assert_eq!(
        std::fs::read(places.workspace().join("images/a.png")).unwrap(),
        b"picture"
    );
    assert_eq!(files.read("images/a.png").unwrap(), b"picture");
}

/// A stand-in for Podman, which runs the program here and says what it was given.
fn podman(places: &Places) -> workbench::testing::Stand {
    let program = places.data.join("podman");
    let log = places.data.join("podman.txt");
    std::fs::write(
        &program,
        format!(
            r#"#!/bin/sh
while [ "$1" != timeout ]; do
  case "$1" in
    --workdir) cd "$2" ;;
    --env-file) echo "$2 $(stat -c %a "$2")" >> "{}"; . "$2" ;;
  esac
  shift
done
shift 3
exec "$@"
"#,
            log.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    workbench::testing::podman_is(program)
}

#[tokio::test]
async fn a_program_is_a_new_file_of_its_workspace_in_the_workbench() {
    let places = places();
    let dir = places.workspace();
    let _stand = podman(&places);
    symlink(places.outside.join("theirs"), dir.join(".cell.env")).unwrap();
    programs_run_in_their_workspace(&places, &workbench::testing::ready()).await;
    places.outside_is_as_it_was();

    // The environment goes in a file no run sees, for the user only, and gone after the run.
    let given = std::fs::read_to_string(places.data.join("podman.txt")).unwrap();
    assert!(!given.is_empty());
    for line in given.lines() {
        let (file, mode) = line.rsplit_once(' ').unwrap();
        assert_eq!(mode, "600");
        assert!(!Path::new(file).starts_with(&dir), "{file}");
        assert!(!Path::new(file).exists(), "{file}");
    }
    assert!(dir.join(".cell.env").symlink_metadata().is_err());
}

#[test]
fn a_saved_file_is_a_new_one_in_a_folder_of_the_workspace() {
    let places = places();
    let dir = places.workspace();
    let files = Workspace::open(&places.data, "c1").unwrap();
    files.save("images/a.png", b"one").unwrap();
    let first = std::fs::metadata(dir.join("images/a.png")).unwrap().ino();
    std::fs::hard_link(dir.join("images/a.png"), dir.join("other")).unwrap();
    files.save("images/a.png", b"two").unwrap();
    assert_eq!(files.read("images/a.png").unwrap(), b"two");
    assert_eq!(files.read("other").unwrap(), b"one");
    assert_eq!(std::fs::metadata(dir.join("other")).unwrap().ino(), first);

    // A link in place of the file goes; one in place of the folder is said, and stays.
    std::fs::remove_file(dir.join("images/a.png")).unwrap();
    symlink(places.outside.join("theirs"), dir.join("images/a.png")).unwrap();
    files.save("images/a.png", b"three").unwrap();
    assert_eq!(files.read("images/a.png").unwrap(), b"three");
    symlink(&places.outside, dir.join("videos")).unwrap();
    std::fs::write(dir.join("notes"), "").unwrap();
    for relative in ["videos/a.mp4", "notes/a.txt"] {
        let refused = files.save(relative, b"x").unwrap_err().to_string();
        assert!(refused.contains("is not a folder"), "{refused}");
        let drawn = places.data.join("drawn");
        std::fs::write(&drawn, "x").unwrap();
        let refused = files.bring(relative, &drawn).unwrap_err().to_string();
        assert!(refused.contains("is not a folder"), "{refused}");
    }
    std::fs::create_dir(dir.join(".cell.py")).unwrap();
    let refused = files.save(".cell.py", b"x").unwrap_err().to_string();
    assert!(refused.contains("is a folder"), "{refused}");
    places.outside_is_as_it_was();
}

#[test]
fn a_folder_replaced_while_a_file_is_saved_leads_nowhere_else() {
    let places = places();
    let dir = places.workspace();
    let files = Workspace::open(&places.data, "c1").unwrap();
    let drawn = places.data.join("drawn");
    for turn in 0..3 {
        files.make_folder("images").unwrap();
        std::fs::write(&drawn, "x").unwrap();
        let (images, aside) = (dir.join("images"), dir.join(format!("aside{turn}")));
        let outside = places.outside.clone();
        let mut left: usize = turn;
        let changing = before_opening(move |_| {
            if left == 0 && images.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                std::fs::rename(&images, &aside).unwrap();
                symlink(&outside, &images).unwrap();
            }
            left = left.saturating_sub(1);
        });
        let _ = files.save("images/a.png", b"x");
        let _ = files.bring("images/b.png", &drawn);
        let _ = files.remove("images/theirs");
        drop(changing);
        places.outside_is_as_it_was();
        assert!(files.save("images/a.png", b"x").is_err());
        std::fs::remove_file(dir.join("images")).unwrap();
    }
}

#[test]
fn a_file_is_read_from_the_workspace_only() {
    let places = places();
    let dir = places.workspace();
    let files = Workspace::open(&places.data, "c1").unwrap();
    files.save("images/a.png", b"picture").unwrap();
    symlink("images/a.png", dir.join("latest.png")).unwrap();
    assert_eq!(files.read("latest.png").unwrap(), b"picture");
    symlink(places.outside.join("theirs"), dir.join("away")).unwrap();
    symlink(&places.outside, dir.join("folder")).unwrap();
    for relative in ["away", "folder/theirs", "../../../../outside/theirs"] {
        let refused = files.read(relative).unwrap_err();
        assert_eq!(
            refused.kind(),
            std::io::ErrorKind::PermissionDenied,
            "{relative}"
        );
    }
    for relative in ["images", "missing"] {
        assert!(files.read(relative).is_err(), "{relative}");
    }
    // The name changes after it was followed.
    let (own, outside) = (dir.join("images/a.png"), places.outside.join("theirs"));
    let _changing = before_opening(move |_| {
        let _ = std::fs::remove_file(&own);
        let _ = symlink(&outside, &own);
    });
    assert!(files.read("images/a.png").is_err());
}

#[test]
fn an_agents_home_gets_its_folders_in_it() {
    let places = places();
    let env = agent_env(&places.data, "a1", false).unwrap();
    assert!(env.home.join(".local/bin").is_dir());
    // Its own link stays, and the environment is given all the same.
    std::fs::remove_dir_all(env.home.join(".local")).unwrap();
    symlink(&places.outside, env.home.join(".local")).unwrap();
    assert_eq!(agent_env(&places.data, "a1", false).unwrap(), env);
    assert!(env.home.join(".local").is_symlink());
    places.outside_is_as_it_was();
}
