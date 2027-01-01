//! The data folder at start: versions, the folder from before v1, and migrations with their
//! backup, on fake folders.

use super::*;
use std::fs;

const APP: &str = "1.0.0";
const TODAY: &str = "2027-01-10";

/// Every file under `dir` with its bytes, to prove a folder unchanged.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .map(|e| {
            let rel = e.path().strip_prefix(dir).unwrap().to_path_buf();
            (rel, fs::read(e.path()).unwrap())
        })
        .collect()
}

/// A folder the way the beta left it: settings, a chat, no manifest.
fn beta_folder(dir: &Path) {
    fs::create_dir_all(dir.join("chat/conversations")).unwrap();
    fs::write(dir.join("settings.json"), r#"{"theme":"dark"}"#).unwrap();
    fs::write(dir.join("chat/conversations/c1.json"), r#"{"id":"c1"}"#).unwrap();
}

fn data_dir(root: &tempfile::TempDir) -> PathBuf {
    root.path().join("io.github.morgadoo.cortex-desktop")
}

#[test]
fn an_empty_folder_gets_every_format_at_its_current_version() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    let current = current_versions();
    assert_eq!(
        prepare(&dir, BeforeV1::SetAside, TODAY, &current, APP),
        Prepared::New
    );
    let manifest = read_manifest(&dir).unwrap().unwrap();
    assert_eq!(manifest.formats.len(), Format::ALL.len());
    assert_eq!(manifest.formats["conversations"], crate::store::SCHEMA);
    assert_eq!(manifest.written_by, APP);
    assert_eq!(inspect(&dir, &current), Found::Marked(current));
}

#[test]
fn only_empty_folders_and_system_files_count_as_empty() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    fs::create_dir_all(dir.join("chat/empty")).unwrap();
    fs::write(dir.join(".DS_Store"), b"x").unwrap();
    assert_eq!(inspect(&dir, &current_versions()), Found::Empty);
    fs::write(dir.join("chat/empty/a.json"), b"{}").unwrap();
    assert_eq!(inspect(&dir, &current_versions()), Found::BeforeV1);
}

#[test]
fn each_formats_version_is_read_from_the_manifest() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    // An app that knows version 5 of everything reads a folder at version 3 of one format.
    let current: Versions = Format::ALL.into_iter().map(|f| (f, 5)).collect();
    for format in Format::ALL {
        let mut found = current.clone();
        found.insert(format, 3);
        write_manifest(&dir, &Manifest::new(&found, APP)).unwrap();
        assert_eq!(
            inspect(&dir, &current),
            Found::Marked(found),
            "{}",
            format.key()
        );
    }
}

#[test]
fn a_format_the_folder_never_had_is_at_its_current_version() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    let current = current_versions();
    let mut older = current.clone();
    older.remove(&Format::Machines);
    write_manifest(&dir, &Manifest::new(&older, "0.9")).unwrap();
    let Found::Marked(found) = inspect(&dir, &current) else {
        panic!("not marked");
    };
    assert_eq!(found, current);
    // Recorded without a step or a backup.
    let done = migrate(&dir, &found, &current, &[], "s", APP).unwrap();
    assert_eq!(
        done,
        Migrated {
            steps: 0,
            backup: None
        }
    );
    assert_eq!(
        read_manifest(&dir).unwrap().unwrap().formats.len(),
        Format::ALL.len()
    );
}

#[test]
fn a_newer_version_is_refused_and_the_folder_left_untouched() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    let current = current_versions();
    let mut newer = current.clone();
    newer.insert(Format::Conversations, crate::store::SCHEMA + 1);
    beta_folder(&dir);
    write_manifest(&dir, &Manifest::new(&newer, "2.0.0")).unwrap();
    let before = snapshot(&dir);
    for policy in [BeforeV1::SetAside, BeforeV1::Keep, BeforeV1::Adopt] {
        let Prepared::Refused(why) = prepare(&dir, policy, TODAY, &current, APP) else {
            panic!("not refused");
        };
        assert!(why.contains("conversations"), "{why}");
    }
    assert_eq!(snapshot(&dir), before);
}

#[test]
fn an_unknown_format_or_layout_or_a_damaged_manifest_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    let current = current_versions();
    fs::create_dir_all(&dir).unwrap();
    for text in [
        r#"{"formatVersion":1,"formats":{"holograms":1}}"#,
        r#"{"formatVersion":2,"formats":{}}"#,
        "{not json",
    ] {
        fs::write(dir.join(MANIFEST), text).unwrap();
        assert!(matches!(inspect(&dir, &current), Found::Newer(_)), "{text}");
        assert!(matches!(
            prepare(&dir, BeforeV1::SetAside, TODAY, &current, APP),
            Prepared::Refused(_)
        ));
        assert_eq!(fs::read_to_string(dir.join(MANIFEST)).unwrap(), text);
    }
}

#[test]
fn a_release_sets_a_folder_from_before_v1_aside_with_every_file() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    beta_folder(&dir);
    let before = snapshot(&dir);
    let current = current_versions();
    let Prepared::SetAside(old) = prepare(&dir, BeforeV1::SetAside, TODAY, &current, APP) else {
        panic!("not set aside");
    };
    assert_eq!(
        old,
        root.path()
            .join("io.github.morgadoo.cortex-desktop-antes-da-v1-2027-01-10")
    );
    assert_eq!(snapshot(&old), before);
    // A clean folder in its place, with the manifest and the notice.
    assert_eq!(inspect(&dir, &current), Found::Marked(current.clone()));
    assert!(!dir.join("settings.json").exists());
    let notice = read_notice(&dir).unwrap();
    assert_eq!(notice.kind, DataNoticeKind::SetAside);
    assert_eq!(Path::new(&notice.folder), old);

    // Another one the same day gets the next free name; the first is kept.
    clear_notice(&dir).unwrap();
    fs::remove_file(dir.join(MANIFEST)).unwrap();
    beta_folder(&dir);
    let Prepared::SetAside(second) = prepare(&dir, BeforeV1::SetAside, TODAY, &current, APP) else {
        panic!("not set aside");
    };
    assert!(second
        .to_string_lossy()
        .ends_with("antes-da-v1-2027-01-10-2"));
    assert_eq!(snapshot(&old), before);
}

#[test]
fn a_debug_build_keeps_a_folder_from_before_v1_or_adopts_it() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    beta_folder(&dir);
    let before = snapshot(&dir);
    let current = current_versions();
    assert_eq!(
        prepare(&dir, BeforeV1::Keep, TODAY, &current, APP),
        Prepared::Kept
    );
    assert_eq!(snapshot(&dir), before);
    assert_eq!(
        fs::read_dir(root.path()).unwrap().count(),
        1,
        "nothing beside it"
    );

    assert_eq!(
        prepare(&dir, BeforeV1::Adopt, TODAY, &current, APP),
        Prepared::Adopted
    );
    let mut after = snapshot(&dir);
    assert!(after.remove(Path::new(MANIFEST)).is_some());
    assert_eq!(after, before);
    assert_eq!(inspect(&dir, &current), Found::Marked(current));
}

#[test]
fn the_notice_is_cleared_once() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    beta_folder(&dir);
    prepare(&dir, BeforeV1::SetAside, TODAY, &current_versions(), APP);
    assert!(read_notice(&dir).is_some());
    clear_notice(&dir).unwrap();
    clear_notice(&dir).unwrap();
    assert!(read_notice(&dir).is_none());
}

#[test]
fn the_formats_with_their_own_version_agree_with_the_manifest() {
    assert_eq!(Format::Conversations.current(), crate::store::SCHEMA);
    assert_eq!(
        Format::ArtifactStore.current(),
        crate::artifacts::ITEMS_FORMAT_VERSION
    );
    let keys: std::collections::BTreeSet<_> = Format::ALL.iter().map(|f| f.key()).collect();
    assert_eq!(keys.len(), Format::ALL.len());
}

// A fake format change: settings.json version 0 has `colour`, version 1 `theme`.

fn rename_colour(dir: &Path) -> Result<(), String> {
    let path = dir.join("settings.json");
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    fs::write(&path, text.replace("colour", "theme")).map_err(|e| e.to_string())
}

/// Changes the file, leaves a new one, then fails.
fn fail_halfway(dir: &Path) -> Result<(), String> {
    fs::write(dir.join("settings.json"), "half").map_err(|e| e.to_string())?;
    fs::write(dir.join("accounts.json"), "new").map_err(|e| e.to_string())?;
    Err("disk full".into())
}

const RENAME: Migration = Migration {
    format: Format::Settings,
    from: 0,
    touches: &["settings.json"],
    run: rename_colour,
};

fn v0_folder(dir: &Path) -> (Versions, Versions) {
    let current: Versions = [(Format::Settings, 1), (Format::Library, 1)].into();
    let found: Versions = [(Format::Settings, 0), (Format::Library, 1)].into();
    fs::create_dir_all(dir.join("chat")).unwrap();
    fs::write(dir.join("settings.json"), r#"{"colour":"dark"}"#).unwrap();
    fs::write(dir.join("chat/memories.json"), "[]").unwrap();
    write_manifest(dir, &Manifest::new(&found, "0.9")).unwrap();
    (found, current)
}

#[test]
fn a_fake_step_from_v0_to_v1_runs_after_a_backup() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    let (found, current) = v0_folder(&dir);
    assert_eq!(inspect(&dir, &current), Found::Marked(found.clone()));
    let done = migrate(&dir, &found, &current, &[RENAME], "2027-01-10-090000", APP).unwrap();
    assert_eq!(done.steps, 1);
    assert_eq!(
        fs::read_to_string(dir.join("settings.json")).unwrap(),
        r#"{"theme":"dark"}"#
    );
    assert_eq!(read_manifest(&dir).unwrap().unwrap().formats["settings"], 1);
    let backup = done.backup.unwrap();
    assert_eq!(backup, dir.join(BACKUPS).join("2027-01-10-090000"));
    assert_eq!(
        fs::read_to_string(backup.join("settings.json")).unwrap(),
        r#"{"colour":"dark"}"#
    );
    let old: Manifest = serde_json::from_slice(&fs::read(backup.join(MANIFEST)).unwrap()).unwrap();
    assert_eq!(old.formats["settings"], 0);
    assert!(backup.join("backup.json").exists());
    // Only what the step touches is copied.
    assert!(!backup.join("chat").exists());
}

#[test]
fn a_failed_step_puts_the_folder_back() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    let (found, current) = v0_folder(&dir);
    let before = snapshot(&dir);
    let failing = Migration {
        touches: &["settings.json", "accounts.json"],
        run: fail_halfway,
        ..RENAME
    };
    let failure =
        migrate(&dir, &found, &current, &[failing], "2027-01-10-090000", APP).unwrap_err();
    assert!(failure.restored);
    assert!(failure.reason.contains("disk full"), "{}", failure.reason);
    let mut after = snapshot(&dir);
    after.retain(|p, _| !p.starts_with(BACKUPS));
    assert_eq!(after, before);
}

#[test]
fn a_missing_step_fails_before_anything_is_touched() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    let (found, current) = v0_folder(&dir);
    let before = snapshot(&dir);
    let failure = migrate(&dir, &found, &current, &[], "s", APP).unwrap_err();
    assert!(failure.restored);
    assert!(failure.reason.contains("settings"), "{}", failure.reason);
    assert_eq!(snapshot(&dir), before);
}

#[test]
fn only_the_two_newest_backups_are_kept() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    for stamp in [
        "2027-01-01-000000",
        "2027-02-01-000000",
        "2027-03-01-000000",
    ] {
        let (found, current) = v0_folder(&dir);
        migrate(&dir, &found, &current, &[RENAME], stamp, APP).unwrap();
    }
    let mut kept: Vec<String> = fs::read_dir(dir.join(BACKUPS))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    kept.sort();
    assert_eq!(kept, ["2027-02-01-000000", "2027-03-01-000000"]);
}

#[test]
fn library_v2_preserves_memories_and_switches_and_runs_once() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let current = current_versions();
    let mut before = current.clone();
    before.insert(Format::Library, 1);
    let path = dir.join("chat/memories.json");
    let old = serde_json::json!({"enabled":false,"update":false,"items":[
        {"id":"one","text":"tea","createdAt":"2026-01-01T00:00:00Z"},
        {"id":"two","text":"coffee","createdAt":"2026-01-02T00:00:00Z","source":"assistant","conversation":"c","scope":"project:p"}
    ]});
    write_json(&path, Storage::Sealed, &old).unwrap();
    let result = migrate(dir, &before, &current, &steps(), "today", "test").unwrap();
    assert_eq!(result.steps, 1);
    assert!(result.backup.is_some());
    let mut expected = old;
    expected["items"][0]["source"] = "unknown".into();
    for i in 0..2 {
        expected["items"][i]["previous"] = serde_json::json!([]);
    }
    assert_eq!(read_json(&path, Storage::Sealed).unwrap(), Some(expected));
    assert_eq!(
        migrate(dir, &current, &current, &steps(), "again", "test")
            .unwrap()
            .steps,
        0
    );
}

/// The folder's parent, where nothing can be made or renamed while this lives. `None` for an
/// administrator, who can write anywhere.
#[cfg(unix)]
struct ReadOnly(PathBuf);

#[cfg(unix)]
impl ReadOnly {
    fn new(dir: &Path) -> Option<Self> {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o500)).unwrap();
        let held = Self(dir.to_path_buf());
        fs::write(dir.join("probe"), "").is_err().then_some(held)
    }
}

#[cfg(unix)]
impl Drop for ReadOnly {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
    }
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_moved_or_marked_is_not_ready() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    let current = current_versions();
    let go = |policy| prepare(&dir, policy, TODAY, &current, APP);
    {
        let Some(_held) = ReadOnly::new(root.path()) else {
            return;
        };
        let new = go(BeforeV1::SetAside);
        assert!(matches!(new, Prepared::NotMarked(_)) && !new.is_ready());
        assert!(!dir.exists());
    }
    // With what stopped it gone, the next start is an ordinary first one.
    assert!(go(BeforeV1::SetAside).is_ready());

    fs::remove_file(dir.join(MANIFEST)).unwrap();
    beta_folder(&dir);
    let before = snapshot(&dir);
    {
        let _held = ReadOnly::new(root.path()).unwrap();
        let old = go(BeforeV1::SetAside);
        assert!(matches!(old, Prepared::NotMoved(_)) && !old.is_ready());
    }
    {
        let _held = ReadOnly::new(&dir).unwrap();
        let adopted = go(BeforeV1::Adopt);
        assert!(matches!(adopted, Prepared::NotMarked(_)) && !adopted.is_ready());
    }
    assert_eq!(snapshot(&dir), before);
    assert!(matches!(go(BeforeV1::SetAside), Prepared::SetAside(_)));
}

#[test]
fn an_old_folder_goes_back_when_the_new_one_cannot_be_marked() {
    let root = tempfile::tempdir().unwrap();
    let dir = data_dir(&root);
    beta_folder(&dir);
    let before = snapshot(&dir);
    for made in [false, true] {
        let mark = || {
            if made {
                fs::create_dir(&dir).unwrap();
            }
            Err("disk full".to_string())
        };
        assert_eq!(set_aside(&dir, TODAY, mark), Err("disk full".into()));
        assert_eq!(snapshot(&dir), before);
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }
}
