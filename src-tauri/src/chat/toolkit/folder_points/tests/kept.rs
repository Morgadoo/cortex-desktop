//! The copies stay where they are: what takes data out of the settings folder leaves them, and no
//! tool reads them.

use serde_json::json;

use super::*;
use crate::tools::connectors::FilesystemConnector;
use crate::tools::registry::Connector as _;

const CONTENT: &str = "a telling content";

/// A request that changed a file, so that its earlier content is a copy.
fn saved() -> Here {
    let here = Here::new();
    here.write("a", CONTENT);
    here.command("chat", 1, || here.write("a", "another"));
    std::fs::write(here.data().join("chat/settings.json"), "{}").unwrap();
    assert!(tells(&here.data().join("chat/restore-points")));
    here
}

/// Whether anything in `folder` has the content in it.
fn tells(folder: &Path) -> bool {
    all(folder).values().any(|entry| entry.contains(CONTENT))
}

#[test]
fn no_backup_has_the_copies() {
    let here = saved();
    let data = here.data();
    crate::chat::backup::daily(&data);
    let backups = data.join("chat/backups");
    assert!(backups.exists() && !tells(&backups));
    // The copy made before a change of format has only what the steps name.
    let points = Path::new("chat/restore-points");
    for step in cortex_store::data_folder::steps() {
        for touched in step.touches.iter().map(Path::new) {
            assert!(!touched.starts_with(points) && !points.starts_with(touched));
        }
    }
}

#[test]
fn neither_a_sync_nor_a_trial_takes_the_copies() {
    let here = saved();
    let remote = here.base.join("remote");
    let key = crate::chat::sync::unlock(&remote, "synthetic sync fixture").unwrap();
    crate::chat::sync::sync_once(&here.data(), &remote, &key);
    // What is synced is sealed, so another device says what came.
    let other = here.base.join("other");
    std::fs::create_dir_all(&other).unwrap();
    crate::chat::sync::sync_once(&other, &remote, &key);
    assert!(!other.join("chat/restore-points").exists());
    let trial = crate::chat::evals::trial_folder(&here.data()).unwrap();
    assert!(trial.dir.join("chat/settings.json").exists());
    assert!(!trial.dir.join("chat/restore-points").exists());
}

#[tokio::test]
async fn the_file_tool_does_not_reach_the_copies() {
    let here = saved();
    // Even with a folder open to every chat that has Cortex's data in it.
    let files = FilesystemConnector::headless(vec![here.base.clone()], vec![here.data()], true);
    for copy in here.copies() {
        let read = files.invoke("fs_read", json!({ "path": copy })).await;
        assert!(read.is_err(), "{read:?}");
    }
    let search = json!({ "query": "telling" });
    let found = files.invoke("fs_search", search).await.unwrap();
    assert!(!found.to_string().contains("restore-points"), "{found}");
}
