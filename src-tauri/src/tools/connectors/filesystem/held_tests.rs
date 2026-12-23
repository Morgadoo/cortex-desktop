//! The file tools keep to the file they checked, also when the folder changes under them.

use super::*;
use crate::support::folder::testing::{before_opening, Changing};
use std::fs;
use std::os::unix::fs::{symlink, MetadataExt as _, PermissionsExt as _};
use tempfile::TempDir;

struct Places {
    _base: TempDir,
    root: PathBuf,
    outside: PathBuf,
    core: FilesystemCore,
}

/// An allowed folder with `d/a.txt`, beside one that is not allowed with files of the same names.
fn places() -> Places {
    let base = tempfile::tempdir().unwrap();
    let real = base.path().canonicalize().unwrap();
    let (root, outside) = (real.join("folder"), real.join("outside"));
    for dir in [&root.join("d"), &outside] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(root.join("d/a.txt"), "inside text").unwrap();
    fs::write(outside.join("a.txt"), "outside text").unwrap();
    let core = FilesystemCore::new(vec![root.clone().into()], vec![], true);
    Places {
        _base: base,
        root,
        outside,
        core,
    }
}

impl Places {
    async fn call(&self, tool: &str, input: Value) -> Result<Value, ToolError> {
        let reach = self.core.global();
        match tool {
            "read" => self.core.fs_read(input, &reach).await,
            "write" => self.core.fs_write(input, &reach).await,
            "edit" => self.core.fs_edit(input, &reach).await,
            "search" => self.core.fs_search(input, &reach).await,
            other => panic!("{other}"),
        }
    }

    /// `d` gives its place to a link that leads outside, once its path was checked.
    fn swapped(&self) -> Changing {
        let (d, outside) = (self.root.join("d"), self.outside.clone());
        before_opening(move |path| {
            if path.starts_with(&d) && !d.is_symlink() {
                fs::rename(&d, d.with_extension("moved")).unwrap();
                symlink(&outside, &d).unwrap();
            }
        })
    }

    /// Nothing outside was made or changed.
    fn untouched(&self) {
        let names: Vec<_> = fs::read_dir(&self.outside)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["a.txt"]);
        assert_eq!(
            fs::read_to_string(self.outside.join("a.txt")).unwrap(),
            "outside text"
        );
    }
}

#[tokio::test]
async fn the_tools_stay_in_their_folder_when_it_changes_under_them() {
    for (tool, input) in [
        ("read", json!({ "path": "d/a.txt" })),
        ("read", json!({ "path": "d/a.txt", "format": "file" })),
        ("write", json!({ "path": "d/a.txt", "content": "x" })),
        ("write", json!({ "path": "d/new.txt", "content": "x" })),
        ("write", json!({ "path": "d/new/deep/f", "content": "x" })),
        (
            "edit",
            json!({ "path": "d/a.txt", "old_string": "text", "new_string": "x" }),
        ),
        ("search", json!({ "query": "text", "root": "d" })),
        (
            "search",
            json!({ "query": "a", "root": "d", "mode": "name" }),
        ),
    ] {
        let p = places();
        let changing = p.swapped();
        let said = p.call(tool, input.clone()).await;
        drop(changing);
        assert!(p.root.join("d").is_symlink(), "{input}: nothing changed");
        assert!(
            matches!(&said, Err(ToolError::ExecutionFailed(m)) if m.contains("changed while")),
            "{input}: {said:?}"
        );
        p.untouched();
    }
}

/// A search that is already under way passes over the folder and gives what else it finds.
#[tokio::test]
async fn a_search_goes_on_without_a_folder_that_became_a_link() {
    for (mode, query) in [("content", "text"), ("name", "a.txt")] {
        let p = places();
        fs::write(p.root.join("a.txt"), "own text").unwrap();
        let changing = p.swapped();
        let said = p
            .call("search", json!({ "query": query, "mode": mode }))
            .await;
        drop(changing);
        let said = said.unwrap();
        assert_eq!(said["count"], 1, "{said}");
        let own = p.root.join("a.txt");
        assert_eq!(said["results"][0]["path"], own.to_str().unwrap());
        p.untouched();
    }
}

/// The file itself gives its place to a link, or to something that is not a file.
#[tokio::test]
async fn a_file_replaced_by_a_link_or_a_folder_is_not_used() {
    for link in [true, false] {
        for (tool, input) in [
            ("read", json!({ "path": "d/a.txt" })),
            ("write", json!({ "path": "d/a.txt", "content": "x" })),
            (
                "edit",
                json!({ "path": "d/a.txt", "old_string": "text", "new_string": "x" }),
            ),
        ] {
            let p = places();
            let (file, outside) = (p.root.join("d/a.txt"), p.outside.join("a.txt"));
            let changing = before_opening(move |path| {
                if path == file && file.is_file() && !file.is_symlink() {
                    fs::remove_file(&file).unwrap();
                    if link {
                        symlink(&outside, &file).unwrap();
                    } else {
                        fs::create_dir(&file).unwrap();
                    }
                }
            });
            let said = p.call(tool, input).await.unwrap_err().to_string();
            drop(changing);
            let why = if link { "changed while" } else { "not a file" };
            assert!(said.contains(why), "{tool}: {said}");
            p.untouched();
        }
    }
}

#[tokio::test]
async fn a_persons_links_inside_their_folder_keep_working() {
    let p = places();
    // From the root of the file system, relative, to a file, and to another allowed folder.
    let other = p.root.with_file_name("other");
    fs::create_dir(&other).unwrap();
    fs::write(other.join("b.txt"), "other text").unwrap();
    symlink(p.root.join("d"), p.root.join("absolute")).unwrap();
    symlink("d", p.root.join("relative")).unwrap();
    symlink("d/a.txt", p.root.join("file")).unwrap();
    symlink(&other, p.root.join("elsewhere")).unwrap();
    let p = Places {
        core: FilesystemCore::new(
            vec![p.root.clone().into(), other.clone().into()],
            vec![],
            true,
        ),
        ..p
    };
    for (path, real) in [
        ("absolute/a.txt", p.root.join("d/a.txt")),
        ("relative/a.txt", p.root.join("d/a.txt")),
        ("file", p.root.join("d/a.txt")),
        ("elsewhere/b.txt", other.join("b.txt")),
    ] {
        let read = p.call("read", json!({ "path": path })).await.unwrap();
        assert_eq!(read["path"], real.to_str().unwrap(), "{path}");
        let edit = json!({ "path": path, "old_string": "text", "new_string": "words" });
        p.call("edit", edit).await.unwrap();
        assert!(fs::read_to_string(&real).unwrap().ends_with("words"));
        let write = json!({ "path": path, "content": "some text" });
        let written = p.call("write", write).await.unwrap();
        assert_eq!(written["created"], false, "{path}");
        assert_eq!(fs::read_to_string(&real).unwrap(), "some text");
    }
    let new = json!({ "path": "absolute/new/c.txt", "content": "c" });
    p.call("write", new).await.unwrap();
    assert_eq!(fs::read_to_string(p.root.join("d/new/c.txt")).unwrap(), "c");
    let search = json!({ "query": "some", "root": "relative" });
    assert_eq!(p.call("search", search).await.unwrap()["count"], 1);
    assert!(p.root.join("file").is_symlink(), "the links stay links");
    p.untouched();
}

#[tokio::test]
async fn an_allowed_folder_can_be_a_link_or_a_single_file() {
    let p = places();
    let link = p.root.with_file_name("link");
    symlink(&p.root, &link).unwrap();
    let p = Places {
        core: FilesystemCore::new(vec![AllowedFolder::choose(&link).unwrap()], vec![], true),
        ..p
    };
    let real = p.root.join("d/a.txt");
    for path in [json!("d/a.txt"), json!(link.join("d/a.txt"))] {
        let read = p.call("read", json!({ "path": path })).await.unwrap();
        assert_eq!(read["path"], real.to_str().unwrap());
    }
    let new = json!({ "path": link.join("x/new.txt"), "content": "new" });
    p.call("write", new).await.unwrap();
    assert!(p.root.join("x/new.txt").is_file());
    let found = p
        .call("search", json!({ "query": "inside" }))
        .await
        .unwrap();
    assert_eq!(found["results"][0]["path"], real.to_str().unwrap());

    let p = Places {
        core: FilesystemCore::new(vec![real.clone().into()], vec![], true),
        ..p
    };
    let read = p.call("read", json!({ "path": real })).await.unwrap();
    assert_eq!(read["content"]["content"], "inside text");
    let write = json!({ "path": real, "content": "one" });
    p.call("write", write).await.unwrap();
    assert_eq!(fs::read_to_string(&real).unwrap(), "one");
}

#[tokio::test]
async fn a_file_removed_meanwhile_is_missing_to_read_and_made_again_to_write() {
    for (tool, input) in [
        ("read", json!({ "path": "d/a.txt" })),
        ("write", json!({ "path": "d/a.txt", "content": "x" })),
        (
            "edit",
            json!({ "path": "d/a.txt", "old_string": "text", "new_string": "x" }),
        ),
    ] {
        let p = places();
        let d = p.root.join("d");
        let changing = before_opening(move |path| {
            // The first time only: the write makes both again.
            if path == d.join("a.txt") && d.with_extension("seen").symlink_metadata().is_err() {
                fs::remove_dir_all(&d).unwrap();
                fs::write(d.with_extension("seen"), "").unwrap();
            }
        });
        let said = p.call(tool, input).await;
        drop(changing);
        let file = p.root.join("d/a.txt");
        if tool == "write" {
            assert_eq!(said.unwrap()["created"], true);
            assert_eq!(fs::read_to_string(file).unwrap(), "x");
        } else {
            let said = said.unwrap_err().to_string();
            assert!(said.contains("not a file"), "{tool}: {said}");
            assert!(!file.exists());
        }
    }
}

/// Another program saves the file by putting a new one in its place, as editors do.
#[tokio::test]
async fn a_file_saved_by_another_program_meanwhile_is_not_lost() {
    for tool in ["write", "edit"] {
        let p = places();
        let file = p.root.join("d/a.txt");
        let mut openings = 0;
        let changing = before_opening({
            let file = file.clone();
            move |path| {
                if path != file {
                    return;
                }
                openings += 1;
                // The second look at the file is the one after the tool wrote it.
                if openings == 2 {
                    fs::write(file.with_extension("tmp"), "theirs text").unwrap();
                    fs::rename(file.with_extension("tmp"), &file).unwrap();
                }
            }
        });
        let input = json!({
            "path": "d/a.txt", "content": "ours", "old_string": "text", "new_string": "x",
        });
        let said = p.call(tool, input).await;
        drop(changing);
        let now = fs::read_to_string(&file).unwrap();
        if tool == "write" {
            let diff = said.unwrap()["diff"].to_string();
            assert!(diff.contains("theirs") && now == "ours", "{diff}: {now}");
        } else {
            let said = said.unwrap_err().to_string();
            assert!(
                said.contains("read it again") && now == "theirs text",
                "{said}"
            );
        }
    }
}

#[tokio::test]
async fn a_write_keeps_the_file_and_its_permissions() {
    let p = places();
    let file = p.root.join("d/a.txt");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o750)).unwrap();
    fs::hard_link(&file, p.root.join("d/same.txt")).unwrap();
    let before = fs::metadata(&file).unwrap();
    let write = json!({ "path": "d/a.txt", "content": "new text" });
    p.call("write", write).await.unwrap();
    let edit = json!({ "path": "d/a.txt", "old_string": "new", "new_string": "newer" });
    p.call("edit", edit).await.unwrap();
    let after = fs::metadata(&file).unwrap();
    assert_eq!((before.ino(), before.mode()), (after.ino(), after.mode()));
    assert_eq!(
        fs::read_to_string(p.root.join("d/same.txt")).unwrap(),
        "newer text"
    );
    // A new file and its folders get what any program's would.
    let new = json!({ "path": "n/new.txt", "content": "x" });
    p.call("write", new).await.unwrap();
    fs::create_dir(p.root.join("m")).unwrap();
    fs::write(p.root.join("m/new.txt"), "x").unwrap();
    for name in ["", "new.txt"] {
        let mode = |dir: &str| fs::metadata(p.root.join(dir).join(name)).unwrap().mode();
        assert_eq!(mode("n"), mode("m"), "{name}");
    }
    // A file that may only be read stays so (root may write it all the same).
    fs::set_permissions(&file, fs::Permissions::from_mode(0o440)).unwrap();
    if fs::OpenOptions::new().write(true).open(&file).is_err() {
        let write = json!({ "path": "d/a.txt", "content": "no" });
        let said = p.call("write", write).await.unwrap_err().to_string();
        assert!(said.contains("Permission denied"), "{said}");
    }
}

/// The rules hold for the file that is open: a kept file that takes the place of another after
/// the check, and one that grows past the limit.
#[tokio::test]
async fn the_rules_hold_for_the_open_file() {
    for (tool, input) in [
        ("read", json!({ "path": "d/a.txt" })),
        ("write", json!({ "path": "d/a.txt", "content": "x" })),
        (
            "edit",
            json!({ "path": "d/a.txt", "old_string": "text", "new_string": "x" }),
        ),
        ("search", json!({ "query": "secret", "root": "d" })),
    ] {
        let p = places();
        let kept = p.root.with_file_name("env");
        fs::write(&kept, "secret text").unwrap();
        let scope = SessionScope {
            hidden: vec![kept.clone()],
            ..SessionScope::global()
        };
        let reach = p.core.reach(&scope);
        let file = p.root.join("d/a.txt");
        let changing = before_opening({
            let (file, kept) = (file.clone(), kept.clone());
            move |path| {
                if path == file && file.exists() {
                    fs::remove_file(&file).unwrap();
                    fs::hard_link(&kept, &file).unwrap();
                }
            }
        });
        let said = match tool {
            "read" => p.core.fs_read(input, &reach).await,
            "write" => p.core.fs_write(input, &reach).await,
            "edit" => p.core.fs_edit(input, &reach).await,
            _ => p.core.fs_search(input, &reach).await,
        };
        drop(changing);
        match said {
            Ok(found) => assert_eq!((tool, &found["count"]), ("search", &json!(0)), "{found}"),
            Err(e) => assert!(e.to_string().contains("local settings"), "{tool}: {e}"),
        }
        assert_eq!(fs::read_to_string(&kept).unwrap(), "secret text");
    }

    let mut p = places();
    p.core.max_file_size_bytes = 20;
    let file = p.root.join("d/a.txt");
    let changing = before_opening(move |path| {
        if path == file {
            fs::write(&file, "text ".repeat(10)).unwrap();
        }
    });
    let edit = json!({ "path": "d/a.txt", "old_string": "inside", "new_string": "x" });
    let said = p.call("edit", edit).await.unwrap_err().to_string();
    assert!(said.contains("file exceeds 20 byte limit"), "{said}");
    let read = json!({ "path": "d/a.txt", "format": "file" });
    let said = p.call("read", read).await.unwrap_err().to_string();
    assert!(said.contains("limit"), "{said}");
    let found = p
        .call("search", json!({ "query": "text", "root": "d" }))
        .await;
    assert_eq!(found.unwrap()["count"], 0);
    drop(changing);
}

/// The size a file has when it is looked at says nothing of what it gives when it is read: this
/// one, of the system, says 0.
#[tokio::test]
async fn a_search_reads_a_file_as_far_as_the_limit() {
    let maps = PathBuf::from(format!("/proc/{}/maps", std::process::id()));
    let text = fs::read_to_string(&maps).unwrap();
    assert!(text.find("[stack]").unwrap() > 4096);
    let mut core = FilesystemCore::new(vec![maps.clone().into()], vec![], false);
    for (limit, found) in [(u64::MAX, 1), (4096, 0)] {
        core.max_file_size_bytes = limit;
        let said = core
            .fs_search(json!({ "query": "[stack]" }), &core.global())
            .await
            .unwrap();
        assert_eq!(said["count"], found, "{limit}: {said}");
    }
}

#[tokio::test]
async fn a_write_over_a_file_longer_than_the_limit_says_there_is_no_diff() {
    let mut p = places();
    p.core.max_file_size_bytes = 16;
    for (old, diff) in [("16 bytes of text", true), ("17 bytes of text!", false)] {
        fs::write(p.root.join("d/a.txt"), old).unwrap();
        let said = p
            .call("write", json!({ "path": "d/a.txt", "content": "new" }))
            .await
            .unwrap();
        assert_eq!(said["diff"].is_string(), diff, "{said}");
        assert_eq!(said["note"].is_string(), !diff, "{said}");
        assert_eq!(fs::read_to_string(p.root.join("d/a.txt")).unwrap(), "new");
    }
}
