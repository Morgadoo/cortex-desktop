//! The data folder when the app starts (V1.2 `data-migrations`): a folder from before versão
//! pessoal 1 is set aside, newer data is refused, and older formats are migrated, before
//! anything else reads the folder. The rules are `cortex_store::data_folder`; this module adds
//! what needs the app: the build's choice, the dialogs and the notice the window shows.
//!
//! Debug builds never move a folder: the owner's own profile was made by them and has no
//! manifest. They log what a release would do; `CORTEX_PRE_V1=move` or `adopt` chooses.

use std::path::{Path, PathBuf};

use cortex_store::data_folder::{self as core, BeforeV1, DataNotice, Prepared};
use log::Level;
use tauri::{App, AppHandle};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::settings::get_config_dir;

/// The environment variable a developer chooses with, in a debug build.
const CHOICE: &str = "CORTEX_PRE_V1";

/// Whether the app can start on its data.
#[derive(Debug, PartialEq)]
pub enum State {
    Open,
    /// Newer data: left untouched, the app does not start on it.
    Refused(String),
    /// Data from before v1 that could not be set aside: left untouched too.
    NotMoved(String),
    /// The folder could not be marked with its version: nothing is saved in it.
    NotMarked(String),
    /// A migration failed; the folder was put back (`restored`) or not.
    Failed {
        reason: String,
        restored: bool,
    },
}

/// How start went, handed from before Tauri to `setup`. What it found is said on standard
/// error at once and written to the log by [`Startup::log`]: the log is not up before Tauri.
#[derive(Debug)]
pub struct Startup {
    pub state: State,
    notes: Vec<(Level, String)>,
}

impl Startup {
    pub fn is_open(&self) -> bool {
        self.state == State::Open
    }

    pub fn log(&self) {
        for (level, text) in &self.notes {
            log::log!(*level, "{text}");
        }
    }

    /// Closes Cortex's own `folders` to other accounts, before the log and the window write there.
    /// What fails is for the log, which the person may share: no path is in it.
    pub fn close_folders(&mut self, folders: [&Option<PathBuf>; 2]) {
        let said = |e| format!("a folder of Cortex may still be open to other accounts: {e}");
        let closed = folders.into_iter().flatten().map(|dir| only_for_owner(dir));
        (self.notes).extend(closed.filter_map(|done| Some((Level::Warn, said(done.err()?)))));
    }
}

/// Takes from `folder` what other accounts may do there, and adds nothing. It is made where it is
/// missing. A link, or the folder of another account, stays as it is.
#[cfg(target_os = "linux")]
fn only_for_owner(folder: &Path) -> std::io::Result<()> {
    use rustix::fs::{fchmod, fstat, open, Mode, OFlags};
    std::fs::create_dir_all(folder)?;
    // What is looked at is what changes, also when a link takes its place meanwhile.
    let held = open(folder, OFlags::NOFOLLOW | OFlags::DIRECTORY, Mode::empty())?;
    let found = fstat(&held)?;
    if found.st_uid != rustix::process::geteuid().as_raw() {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    Ok(fchmod(&held, Mode::from_raw_mode(found.st_mode & 0o7700))?)
}

/// macOS keeps both inside `~/Library`, and Windows inside the profile, which are the person's own.
#[cfg(not(target_os = "linux"))]
fn only_for_owner(_: &Path) -> std::io::Result<()> {
    Ok(())
}

/// What to do with a folder from before v1: release builds always set it aside, debug builds
/// only when told to.
fn policy(debug: bool, choice: Option<&str>) -> BeforeV1 {
    match (debug, choice) {
        (false, _) => BeforeV1::SetAside,
        (true, Some("move")) => BeforeV1::SetAside,
        (true, Some("adopt")) => BeforeV1::Adopt,
        (true, _) => BeforeV1::Keep,
    }
}

/// Readies the folder and, only when the app may start on it, opens it with its key (`unlock`).
pub fn start(dir: &Path, unlock: impl FnOnce()) -> Startup {
    // Before it may be set aside; [`Startup::close_folders`] closes the one that takes its place.
    let _ = only_for_owner(dir);
    let (prepared, notes) = prepare(dir);
    if prepared.is_ready() {
        unlock();
    }
    finish(dir, prepared, notes)
}

/// First, before the key is read or anything opens a file in the folder. Returns what it did
/// and what to say about it.
fn prepare(dir: &Path) -> (Prepared, Vec<(Level, String)>) {
    let choice = std::env::var(CHOICE).ok();
    let prepared = core::prepare(
        dir,
        policy(cfg!(debug_assertions), choice.as_deref()),
        &chrono::Local::now().format("%Y-%m-%d").to_string(),
        &core::current_versions(),
        env!("CARGO_PKG_VERSION"),
    );
    let note = match &prepared {
        Prepared::SetAside(old) => Some((
            Level::Info,
            format!(
                "the data folder was made before v1; set aside in {} and started clean",
                old.display()
            ),
        )),
        Prepared::Kept => Some((
            Level::Warn,
            format!(
                "the data folder {} was made before v1. A release build moves it aside and \
                 starts clean; this debug build leaves it. Set {CHOICE}=adopt to keep its data \
                 as v1, or {CHOICE}=move to set it aside",
                dir.display()
            ),
        )),
        Prepared::Adopted => Some((
            Level::Info,
            "the data folder from before v1 is now marked as v1".into(),
        )),
        Prepared::NotMoved(e) => Some((
            Level::Error,
            format!(
                "the data folder from before v1 could not be set aside ({e}); left as it is, \
                 tried again at the next start"
            ),
        )),
        Prepared::NotMarked(e) => Some((
            Level::Error,
            format!("the version of the data folder could not be written: {e}"),
        )),
        Prepared::Refused(why) => Some((
            Level::Error,
            format!("the data folder was written by a newer Cortex: {why}"),
        )),
        Prepared::New | Prepared::Marked(_) => None,
    };
    (prepared, note.into_iter().collect())
}

/// Then, with the key in hand: the migration steps, which may read sealed files.
pub fn finish(dir: &Path, prepared: Prepared, mut notes: Vec<(Level, String)>) -> Startup {
    let state = match prepared {
        Prepared::Refused(why) => State::Refused(why),
        Prepared::NotMoved(why) => State::NotMoved(why),
        Prepared::NotMarked(why) => State::NotMarked(why),
        // The steps read encrypted files: they wait for the start that has the key. Until then
        // nothing is written, and the window says that the data is locked.
        Prepared::Marked(_) if crate::chat::at_rest::is_locked(dir) => State::Open,
        Prepared::Marked(found) => {
            let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M%S").to_string();
            let steps = core::steps();
            match core::migrate(
                dir,
                &found,
                &core::possible(dir, &found, &core::current_versions(), &steps),
                &steps,
                &stamp,
                env!("CARGO_PKG_VERSION"),
            ) {
                Ok(done) => {
                    if done.steps > 0 {
                        notes.push((
                            Level::Info,
                            format!(
                                "data migrated: {} steps, backup in {:?}",
                                done.steps, done.backup
                            ),
                        ));
                    }
                    State::Open
                }
                Err(failure) => {
                    notes.push((
                        Level::Error,
                        format!(
                            "data migration failed ({}); put back: {}",
                            failure.reason, failure.restored
                        ),
                    ));
                    State::Failed {
                        reason: failure.reason,
                        restored: failure.restored,
                    }
                }
            }
        }
        Prepared::New | Prepared::SetAside(_) | Prepared::Kept | Prepared::Adopted => State::Open,
    };
    for (_, text) in &notes {
        eprintln!("cortex: {text}");
    }
    Startup { state, notes }
}

/// When the app cannot start on its data: one dialog in the window's language, then quit.
/// Nothing else has run, so nothing wrote to the folder.
pub fn show_blocked(app: &App, startup: &Startup) {
    let dir = get_config_dir(app.handle()).ok();
    let ui_text = dir
        .as_deref()
        .map(crate::chat::ui_language::text_before_data)
        .map(|t| Box::new(t) as Box<dyn Fn(&str) -> String>)
        .unwrap_or_else(|| Box::new(|s: &str| s.to_string()));
    let with_cause = |body: String, why: &str| {
        let folder = dir.as_deref().unwrap_or(Path::new("")).display();
        format!("{body}\n\n{folder}\n{why}")
    };
    let (title, body) = match &startup.state {
        State::Refused(_) => (
            ui_text("Cortex can’t open your data"),
            ui_text("Your data was saved by a newer version of Cortex. This version can’t read it, so it left it untouched. Install the latest version of Cortex to continue."),
        ),
        State::NotMoved(why) => (
            ui_text("Cortex couldn’t set your old data aside"),
            with_cause(ui_text("Your data is from an early version of Cortex, which this one can’t read. Cortex keeps it by giving its folder another name, and that failed, so it didn’t start. Your data is still there. Close other programs that use this folder, check that you can change the folder it is in, and open Cortex again."), why),
        ),
        State::NotMarked(why) => (
            ui_text("Cortex couldn’t prepare its folder"),
            with_cause(ui_text("Cortex couldn’t write in the folder where it keeps your data, so it didn’t start and saved nothing. Check that the disk has free space and that you can change this folder, and open Cortex again."), why),
        ),
        State::Failed { restored: true, .. } => (
            ui_text("Cortex couldn’t update your data"),
            ui_text("Cortex couldn’t bring your data up to this version, so it put it back as it was. Nothing was lost. Install the version of Cortex you used before to keep working."),
        ),
        State::Failed { restored: false, .. } => (
            ui_text("Cortex couldn’t update your data"),
            ui_text("Cortex couldn’t bring your data up to this version. A copy of your data from before is in the “data-backups” folder inside Cortex’s data folder."),
        ),
        State::Open => return,
    };
    eprintln!("cortex: {title}. {body}");
    let handle = app.handle().clone();
    app.dialog()
        .message(body)
        .title(title)
        .kind(MessageDialogKind::Error)
        .buttons(MessageDialogButtons::OkCustom(ui_text("Close")))
        .show(move |_| handle.exit(1));
}

/// The notice the window shows once, if any: a folder from before v1 was set aside.
#[tauri::command]
pub fn data_folder_notice(app: AppHandle) -> Result<Option<DataNotice>, String> {
    Ok(core::read_notice(&get_config_dir(&app)?))
}

/// The person read the notice; the old folder stays.
#[tauri::command]
pub fn dismiss_data_folder_notice(app: AppHandle) -> Result<(), String> {
    core::clear_notice(&get_config_dir(&app)?).map_err(|e| e.to_string())
}

/// Opens the folder the notice names in the system's file manager. The page names no path.
#[tauri::command]
pub fn open_old_data_folder(app: AppHandle) -> Result<(), String> {
    let notice = core::read_notice(&get_config_dir(&app)?).ok_or("There is no old folder.")?;
    open::that_detached(&notice.folder).map_err(|e| format!("The folder could not be opened: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_always_sets_a_folder_from_before_v1_aside() {
        for choice in [None, Some("move"), Some("adopt"), Some("keep")] {
            assert_eq!(policy(false, choice), BeforeV1::SetAside, "{choice:?}");
        }
    }

    #[test]
    fn a_debug_build_moves_it_only_when_told() {
        assert_eq!(policy(true, None), BeforeV1::Keep);
        assert_eq!(policy(true, Some("yes")), BeforeV1::Keep);
        assert_eq!(policy(true, Some("move")), BeforeV1::SetAside);
        assert_eq!(policy(true, Some("adopt")), BeforeV1::Adopt);
    }

    #[test]
    fn a_debug_build_leaves_the_owners_folder_where_it_is() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("io.github.morgadoo.cortex-desktop");
        std::fs::create_dir_all(dir.join("chat")).unwrap();
        std::fs::write(dir.join("settings.json"), "{}").unwrap();
        let prepared = core::prepare(
            &dir,
            policy(true, None),
            "2027-01-10",
            &core::current_versions(),
            "1.0.0",
        );
        assert_eq!(prepared, Prepared::Kept);
        assert_eq!(finish(&dir, prepared, Vec::new()).state, State::Open);
        assert!(dir.join("settings.json").exists());
        assert!(!dir.join(core::MANIFEST).exists());
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_v1_folder_opens_and_a_newer_one_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("data");
        assert_eq!(prepare(&dir).0, Prepared::New);
        let (prepared, notes) = prepare(&dir);
        assert_eq!(finish(&dir, prepared, notes).state, State::Open);

        let mut newer = core::current_versions();
        newer.insert(core::Format::Settings, 99);
        core::write_manifest(&dir, &core::Manifest::new(&newer, "9.0.0")).unwrap();
        let (prepared, notes) = prepare(&dir);
        assert_eq!(notes.len(), 1, "said, to the log and on standard error");
        assert!(matches!(
            finish(&dir, prepared, notes).state,
            State::Refused(_)
        ));
    }

    #[test]
    fn only_a_folder_that_is_ready_is_opened_with_its_key() {
        use std::cell::Cell;
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("data");
        let opened = Cell::new(0);
        let go = || start(&dir, || opened.set(opened.get() + 1)).state;
        assert_eq!((go(), opened.get()), (State::Open, 1));
        assert_eq!((go(), opened.get()), (State::Open, 2));
        let mut newer = core::current_versions();
        newer.insert(core::Format::Settings, 99);
        core::write_manifest(&dir, &core::Manifest::new(&newer, "9.0.0")).unwrap();
        assert!(matches!(go(), State::Refused(_)));
        assert_eq!(opened.get(), 2);
        // Where the folder should be there is a file: it cannot be marked.
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(&dir, "").unwrap();
        assert!(!matches!(go(), State::Open));
        assert_eq!(opened.get(), 2);
        for (prepared, state) in [
            (Prepared::NotMoved("x".into()), State::NotMoved("x".into())),
            (
                Prepared::NotMarked("x".into()),
                State::NotMarked("x".into()),
            ),
        ] {
            assert_eq!(finish(&dir, prepared, Vec::new()).state, state);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn other_accounts_lose_what_they_could_do_and_nobody_gains() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let mode = |dir: &Path| dir.metadata().unwrap().permissions().mode() & 0o7777;
        for (before, after) in [
            (0o755, 0o700),
            (0o777, 0o700),
            (0o555, 0o500),
            (0o700, 0o700),
            (0o500, 0o500),
        ] {
            let dir = root.path().join(format!("{before:o}"));
            std::fs::create_dir(&dir).unwrap();
            std::fs::write(dir.join("file"), "").unwrap();
            let file = mode(&dir.join("file"));
            std::fs::set_permissions(&dir, PermissionsExt::from_mode(before)).unwrap();
            only_for_owner(&dir).unwrap();
            assert_eq!(mode(&dir), after, "{before:o}");
            assert_eq!(
                mode(&dir.join("file")),
                file,
                "what is inside is not touched"
            );
        }
        // A first start: the folder is closed from its beginning, and the one above is not touched.
        let above = root.path().join("above");
        std::fs::create_dir(&above).unwrap();
        std::fs::set_permissions(&above, PermissionsExt::from_mode(0o755)).unwrap();
        only_for_owner(&above.join("new")).unwrap();
        assert_eq!((mode(&above), mode(&above.join("new"))), (0o755, 0o700));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_link_and_the_folder_of_another_account_stay_as_they_are() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let (dir, link) = (root.path().join("elsewhere"), root.path().join("link"));
        std::fs::create_dir(&dir).unwrap();
        std::fs::set_permissions(&dir, PermissionsExt::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert!(only_for_owner(&link).is_err());
        let mode = dir.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o7777, 0o755);
        if !rustix::process::geteuid().is_root() {
            let refused = only_for_owner(Path::new("/usr")).unwrap_err();
            assert_eq!(refused.kind(), std::io::ErrorKind::PermissionDenied);
            assert_eq!(
                refused.raw_os_error(),
                None,
                "the system was not asked to change it"
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_that_cannot_be_closed_is_said_without_its_path_and_cortex_starts() {
        let root = tempfile::tempdir().unwrap();
        let (dir, local) = (root.path().join("data"), root.path().join("local"));
        std::fs::write(&local, "").unwrap();
        let mut startup = start(&dir, || ());
        startup.close_folders([&Some(dir), &Some(local)]);
        assert!(startup.is_open());
        assert_eq!(startup.notes.len(), 1, "{:?}", startup.notes);
        let (level, said) = &startup.notes[0];
        assert_eq!(*level, Level::Warn);
        assert!(!said.contains(root.path().to_str().unwrap()), "{said}");
    }

    #[test]
    fn a_migration_waits_for_the_key_of_encrypted_data() {
        use crate::chat::at_rest;
        if !crate::chat::audit::isolated("a_migration_waits_for_the_key_of_encrypted_data") {
            return;
        }
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("data");
        prepare(&dir);
        let mut before = core::current_versions();
        before.insert(core::Format::Library, 1);
        core::write_manifest(&dir, &core::Manifest::new(&before, "1.0.0")).unwrap();
        let key = at_rest::new_key();
        at_rest::enable_with(&dir, key).unwrap();
        let memories = dir.join("chat/memories.json");
        at_rest::write(&memories, r#"{"items":[{"text":"a fact"}]}"#).unwrap();
        let sealed = std::fs::read(&memories).unwrap();
        let start = || {
            let (prepared, notes) = prepare(&dir);
            finish(&dir, prepared, notes).state
        };

        at_rest::unlock(dir.clone(), None);
        assert_eq!(start(), State::Open);
        assert_eq!(std::fs::read(&memories).unwrap(), sealed);
        // A plain file in its place is not migrated until the person accepts it.
        at_rest::unlock(dir.clone(), Some(key));
        let plain = r#"{"items":[{"text":"another fact"}]}"#;
        std::fs::write(&memories, plain).unwrap();
        assert_eq!(start(), State::Open);
        assert_eq!(std::fs::read_to_string(&memories).unwrap(), plain);
        assert!(!dir.join(core::BACKUPS).exists());
        assert_eq!(at_rest::accept(&dir, &["chat/memories.json".into()]), Ok(1));
        assert_eq!(start(), State::Open);
        assert!(at_rest::read_to_string(&memories)
            .unwrap()
            .contains("source"));
    }

    #[test]
    fn the_copy_before_a_migration_is_encrypted() {
        use crate::chat::at_rest;
        if !crate::chat::audit::isolated("the_copy_before_a_migration_is_encrypted") {
            return;
        }
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("data");
        prepare(&dir);
        let mut before = core::current_versions();
        before.insert(core::Format::Library, 1);
        core::write_manifest(&dir, &core::Manifest::new(&before, "1.0.0")).unwrap();
        at_rest::enable_with(&dir, at_rest::new_key()).unwrap();
        // One that could not be encrypted yet.
        std::fs::write(dir.join("chat/encryption.json"), r#"{"enabled":true}"#).unwrap();
        let text = r#"{"items":[{"text":"a fact"}]}"#;
        std::fs::write(dir.join("chat/memories.json"), text).unwrap();
        let (prepared, notes) = prepare(&dir);
        assert_eq!(finish(&dir, prepared, notes).state, State::Open);
        let backups = std::fs::read_dir(dir.join(core::BACKUPS)).unwrap();
        let backup = backups.flatten().next().unwrap().path();
        let copy = backup.join("chat/memories.json");
        assert!(std::fs::read(&copy).unwrap().starts_with(at_rest::MAGIC));
        assert_eq!(at_rest::read_to_string(&copy).unwrap(), text);
        // What was plain and is read as plain stays so.
        let manifest = std::fs::read(backup.join(core::MANIFEST)).unwrap();
        assert!(!manifest.starts_with(at_rest::MAGIC));
    }
}
