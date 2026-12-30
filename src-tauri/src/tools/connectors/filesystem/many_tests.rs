//! `fs_move` and `fs_delete`: what they refuse, file by file.

use super::*;
use tempfile::tempdir;

fn core(root: &Path) -> FilesystemCore {
    FilesystemCore::new(vec![root.into()], vec![], true)
}

#[tokio::test]
async fn a_move_never_replaces_and_says_which_pair_stayed() {
    let dir = tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    for name in ["a", "b", "c"] {
        std::fs::write(root.join(name), name).unwrap();
    }
    std::fs::create_dir(root.join("folder")).unwrap();
    let core = core(&root);
    let pair = |from: &str, to: &str| json!({ "from": from, "to": to });
    let moves = [
        pair("a", "b"),
        pair("c", "new/deep/c"),
        pair("missing", "d"),
        pair("folder", "e"),
        pair("a", ".git/hooks/post-commit"),
        pair("a", "../outside"),
        // Two files with one new name: the first gets it.
        pair("a", "one"),
        pair("b", "one"),
    ];
    let input = json!({ "moves": moves });
    let done = core.fs_move(input, &core.global()).await.unwrap();
    assert_eq!(done["moved"], 2, "{done}");
    let left: Vec<_> = done["not_moved"].as_array().unwrap().iter().collect();
    assert_eq!(left.len(), 6, "{done}");
    assert!(left
        .iter()
        .any(|l| l["to"] == "b" && l["why"].to_string().contains("already")));
    let text = |name: &str| std::fs::read_to_string(root.join(name)).unwrap();
    assert_eq!(
        (text("one"), text("b"), text("new/deep/c")),
        ("a".into(), "b".into(), "c".into())
    );
    assert!(!root.join(".git").exists() && root.join("folder").is_dir());
    let nothing = json!({ "moves": [pair("missing", "d")] });
    assert!(core.fs_move(nothing, &core.global()).await.is_err());
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_or_a_hidden_file_is_neither_moved_nor_deleted() {
    let dir = tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    for name in ["kept.env", "real", "plain"] {
        std::fs::write(root.join(name), name).unwrap();
    }
    std::fs::hard_link(root.join("kept.env"), root.join("same.txt")).unwrap();
    std::os::unix::fs::symlink("real", root.join("link")).unwrap();
    let core = core(&root);
    let scope = SessionScope {
        hidden: vec![root.join("kept.env")],
        ..SessionScope::global()
    };
    let reach = core.reach(&scope);
    let names = ["kept.env", "same.txt", "link", "plain"];
    let moves: Vec<_> = names[..3]
        .iter()
        .map(|name| json!({ "from": name, "to": "taken.txt" }))
        .collect();
    assert!(core
        .fs_move(json!({ "moves": moves }), &reach)
        .await
        .is_err());
    let done = core
        .fs_delete(json!({ "paths": names }), &reach)
        .await
        .unwrap();
    assert_eq!(done["deleted"], 1, "{done}");
    assert_eq!(done["not_deleted"].as_array().unwrap().len(), 3);
    assert!(names[..3]
        .iter()
        .all(|name| root.join(name).symlink_metadata().is_ok()));
    assert!(root.join("real").exists() && !root.join("plain").exists());
}

#[tokio::test]
async fn a_folder_that_is_only_read_keeps_its_files() {
    let dir = tempdir().unwrap();
    std::fs::write(dir.path().join("a"), "a").unwrap();
    let core = FilesystemCore::new(vec![dir.path().into()], vec![], false);
    let moves = json!({ "moves": [{ "from": "a", "to": "b" }] });
    assert!(core.fs_move(moves, &core.global()).await.is_err());
    let paths = json!({ "paths": ["a"] });
    assert!(core.fs_delete(paths, &core.global()).await.is_err());
    assert!(dir.path().join("a").exists());
}
