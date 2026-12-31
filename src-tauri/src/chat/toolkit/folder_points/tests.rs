use std::collections::{BTreeMap, HashSet};
use std::fs::Permissions;
use std::os::unix::fs::{symlink, MetadataExt as _, PermissionsExt};
use std::path::{Path, PathBuf};

use super::plan::{Doubt, Line, Plan};
use super::record::Record;
use super::state::Marks;
use super::*;
use crate::chat::at_rest;
use crate::tools::session_scope::Saving;

mod ended;
mod kept;
mod listed;

/// The person's folder, another one next to it, and Cortex's data.
struct Here {
    /// Removes it all; `None` where another program made it.
    _dir: Option<tempfile::TempDir>,
    base: PathBuf,
    settings: Settings,
}

impl Here {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let here = Self::at(&dir.path().canonicalize().unwrap());
        Self {
            _dir: Some(dir),
            ..here
        }
    }

    fn at(base: &Path) -> Self {
        for name in ["folder", "outside", "data/chat"] {
            std::fs::create_dir_all(base.join(name)).unwrap();
        }
        let mut settings = Settings::default();
        // The disk of a test may be small.
        settings.keeping.free = 0;
        Self {
            _dir: None,
            base: base.into(),
            settings,
        }
    }

    fn data(&self) -> PathBuf {
        self.base.join("data")
    }

    fn path(&self, name: &str) -> PathBuf {
        self.base.join("folder").join(name)
    }

    fn folder(&self) -> AllowedFolder {
        AllowedFolder::choose(&self.base.join("folder")).unwrap()
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.path(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn text(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.path(name)).ok()
    }

    fn request(&self, chat: &str, turn: u32) -> Request {
        Request::new(
            self.data(),
            vec![self.data()],
            chat.into(),
            turn,
            self.settings,
            Box::new(|| false),
        )
    }

    /// A request of `chat` with one command, which does `work`.
    fn command(&self, chat: &str, turn: u32, work: impl FnOnce()) {
        let request = self.request(chat, turn);
        request.before_command(&self.folder()).unwrap();
        work();
        request.end();
    }

    fn store(&self) -> Store {
        Store::open(&self.data(), &self.folder()).unwrap()
    }

    fn records(&self) -> Vec<Record> {
        self.store().records().unwrap()
    }

    fn plan(&self, chat: &str, before: u32) -> Plan {
        let open = Folder::allowed(&self.folder()).unwrap();
        plan::plan(&self.store(), &open, chat, before).unwrap()
    }

    /// The paths that are sure, as the person finds them picked.
    fn sure(&self, chat: &str, before: u32) -> HashSet<PathBuf> {
        let lines = self.plan(chat, before).lines.into_iter();
        let sure = lines.filter(|line| line.doubt.is_none());
        sure.map(|line| line.place.0).collect()
    }

    fn back(&self, chat: &str, before: u32) -> WentBack {
        let sure = self.sure(chat, before);
        self.back_at(chat, before, &sure).unwrap()
    }

    fn back_at(
        &self,
        chat: &str,
        before: u32,
        picked: &HashSet<PathBuf>,
    ) -> Result<WentBack, NotSaved> {
        let picks = self.picks(chat, before, picked)?;
        self.back_with(chat, before, &picks)
    }

    /// The paths `picked` as the person sees them now.
    fn picks(
        &self,
        chat: &str,
        before: u32,
        picked: &HashSet<PathBuf>,
    ) -> Result<Vec<FolderPick>, NotSaved> {
        let plan = plan_for(&self.data(), &self.folder(), chat, before)?;
        let lines = plan.lines.into_iter();
        let lines = lines.filter(|line| picked.contains(&line.path.0));
        let picks = lines.map(|line| FolderPick {
            path: line.path,
            seen: line.seen,
        });
        Ok(picks.collect())
    }

    fn back_with(
        &self,
        chat: &str,
        before: u32,
        picks: &[FolderPick],
    ) -> Result<WentBack, NotSaved> {
        let (data, folder) = (self.data(), self.folder());
        go_back(&data, &folder, chat, before, picks, &self.settings)
    }

    /// Everything in the folder: what each path is, holds and allows.
    fn all(&self) -> BTreeMap<PathBuf, String> {
        all(&self.base.join("folder"))
    }

    /// The files of the copies.
    fn copies(&self) -> Vec<PathBuf> {
        let root = self.data().join("chat/restore-points");
        walkdir::WalkDir::new(root)
            .into_iter()
            .map(|entry| entry.unwrap().into_path())
            .filter(|path| path.is_file())
            .filter(|path| path.components().any(|part| part.as_os_str() == "objects"))
            .collect()
    }
}

fn all(folder: &Path) -> BTreeMap<PathBuf, String> {
    let mut all = BTreeMap::new();
    for entry in walkdir::WalkDir::new(folder).min_depth(1) {
        let entry = entry.unwrap();
        let mode = entry.metadata().unwrap().mode() & 0o777;
        let what = if entry.file_type().is_symlink() {
            format!("link {}", entry.path().read_link().unwrap().display())
        } else if entry.file_type().is_dir() {
            format!("folder {mode:o}")
        } else {
            let text = std::fs::read(entry.path()).unwrap();
            format!("file {mode:o} {}", String::from_utf8_lossy(&text))
        };
        all.insert(entry.path().strip_prefix(folder).unwrap().into(), what);
    }
    all
}

fn line<'a>(plan: &'a Plan, name: &str) -> &'a Line {
    let mut lines = plan.lines.iter();
    lines
        .find(|line| line.place.0 == Path::new(name))
        .unwrap_or_else(|| panic!("no line for {name}"))
}

fn picked(names: &[&str]) -> HashSet<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

#[test]
fn what_a_command_did_goes_back_as_it_was() {
    let here = Here::new();
    for (name, text) in [
        ("a.txt", "a"),
        ("sub/b.txt", "b"),
        ("sub/run.sh", "run"),
        ("c", "c"),
    ] {
        here.write(name, text);
    }
    std::fs::set_permissions(here.path("sub/run.sh"), Permissions::from_mode(0o750)).unwrap();
    std::fs::create_dir(here.path("empty")).unwrap();
    symlink("a.txt", here.path("link")).unwrap();
    let before = here.all();
    let number = std::fs::metadata(here.path("c")).unwrap().ino();
    here.command("chat", 1, || {
        here.write("a.txt", "changed");
        std::fs::remove_dir_all(here.path("sub")).unwrap();
        std::fs::remove_dir(here.path("empty")).unwrap();
        std::fs::remove_file(here.path("link")).unwrap();
        symlink("elsewhere", here.path("link")).unwrap();
        std::fs::create_dir(here.path("new")).unwrap();
        std::fs::rename(here.path("c"), here.path("new/c2")).unwrap();
        here.write("new/deep/d", "d");
    });
    let after = here.all();
    let done = here.back("chat", 1);
    assert!(done.not_done.is_empty(), "{:?}", done.not_done);
    assert_eq!(here.all(), before);
    let c = std::fs::metadata(here.path("c")).unwrap();
    assert_eq!(c.ino(), number, "a file that was moved is moved back");
    // Going back is itself undone the same way.
    here.back("chat", 2);
    assert_eq!(here.all(), after);
}

#[test]
fn going_back_undoes_the_later_requests_too() {
    let here = Here::new();
    here.write("a", "0");
    for turn in 1..=5 {
        here.command("chat", turn, || here.write("a", &turn.to_string()));
    }
    here.command("chat", 6, || {});
    here.back("chat", 3);
    assert_eq!(here.text("a").unwrap(), "2");
    here.back("chat", 1);
    assert_eq!(here.text("a").unwrap(), "0");
}

#[test]
fn what_the_person_changed_stays_unless_picked() {
    let here = Here::new();
    for name in ["after", "between", "theirs", "mine"] {
        here.write(name, "first");
    }
    here.command("chat", 1, || {
        for name in ["after", "between", "theirs"] {
            here.write(name, "by the chat");
        }
        here.write("made", "by the chat");
    });
    here.write("between", "by the person");
    here.write("mine", "by the person");
    here.command("chat", 2, || here.write("between", "by the chat again"));
    here.write("after", "by the person");
    here.write("made", "by the person");
    here.write("new", "by the person");
    let plan = here.plan("chat", 1);
    for name in ["after", "between", "made"] {
        assert_eq!(line(&plan, name).doubt, Some(Doubt::Changed), "{name}");
    }
    assert_eq!(line(&plan, "theirs").doubt, None);
    assert_eq!(plan.lines.len(), 4, "the person's own files are not listed");
    here.back("chat", 1);
    assert_eq!(here.text("theirs").unwrap(), "first");
    for name in ["after", "mine", "made", "new"] {
        assert_eq!(here.text(name).unwrap(), "by the person", "{name}");
    }
    assert_eq!(here.text("between").unwrap(), "by the chat again");
    here.back_at("chat", 1, &picked(&["after"])).unwrap();
    assert_eq!(here.text("after").unwrap(), "first");
}

/// The list was right when the person saw it, and they saved a file before they went back.
#[test]
fn what_changed_since_the_list_stops_it() {
    let here = chats_changes();
    let picks = here.picks("chat", 1, &here.sure("chat", 1)).unwrap();
    assert_eq!(picks.len(), 3);
    here.write("a", MINE);
    let told = here.back_with("chat", 1, &picks);
    assert!(matches!(told, Err(NotSaved::ChangedSince)), "{told:?}");
    assert_eq!(here.text("a").unwrap(), MINE);
    assert_eq!(here.text("b"), None, "nothing is put back");
    assert_eq!(here.text("c").unwrap(), "the chat's");
}

/// Or they save it while Cortex goes back: at each opening of a file, in both ways that programs
/// save.
#[test]
fn what_the_person_saves_while_going_back_stays() {
    for (name, in_place) in [("a", true), ("a", false), ("c", true), ("c", false)] {
        for at in 1.. {
            let here = chats_changes();
            let picks = here.picks("chat", 1, &here.sure("chat", 1)).unwrap();
            let (path, new) = (here.path(name), here.path("new"));
            let count = std::rc::Rc::new(std::cell::Cell::new(0));
            let counted = count.clone();
            let changing = crate::support::folder::testing::before_opening(move |_| {
                counted.set(counted.get() + 1);
                if counted.get() == at && in_place {
                    std::fs::write(&path, MINE).unwrap();
                } else if counted.get() == at {
                    std::fs::write(&new, MINE).unwrap();
                    std::fs::rename(&new, &path).unwrap();
                }
            });
            let _ = here.back_with("chat", 1, &picks);
            drop(changing);
            if count.get() < at {
                assert!(at > 5, "{at}");
                break;
            }
            let there = here.text(name);
            assert_eq!(there.as_deref(), Some(MINE), "{name} at {at}, {in_place}");
        }
    }
}

const MINE: &str = "saved by the person";

/// A request that changed `a`, removed `b` and made `c`.
fn chats_changes() -> Here {
    let here = Here::new();
    here.write("a", "0");
    here.write("b", "0");
    here.command("chat", 1, || {
        here.write("a", "the chat's");
        std::fs::remove_file(here.path("b")).unwrap();
        here.write("c", "the chat's");
    });
    here
}

#[test]
fn another_chats_change_is_named_and_stays() {
    let here = Here::new();
    here.write("a", "0");
    here.write("b", "0");
    here.command("first", 1, || {
        here.write("a", "first");
        here.write("b", "first");
    });
    here.command("second", 1, || here.write("a", "second"));
    let plan = here.plan("first", 1);
    let other = Some(Doubt::OtherChat("second".into()));
    assert_eq!(line(&plan, "a").doubt, other);
    assert_eq!(line(&plan, "b").doubt, None);
    here.back("first", 1);
    assert_eq!(here.text("a").unwrap(), "second");
    assert_eq!(here.text("b").unwrap(), "0");
    // Two that worked at the same time: whose change it is cannot be told.
    let (one, two) = (here.request("first", 2), here.request("second", 2));
    one.before_command(&here.folder()).unwrap();
    two.before_command(&here.folder()).unwrap();
    here.write("b", "by one of them");
    one.end();
    two.end();
    let n = here.records().last().unwrap().n;
    let plan = here.plan("first", n - 1);
    assert_eq!(line(&plan, "b").doubt, other);
}

#[test]
fn names_that_changed_places_get_them_back() {
    let here = Here::new();
    for name in ["a", "b", "x", "y", "z"] {
        here.write(name, name);
    }
    let before = here.all();
    let rename = |from: &str, to: &str| std::fs::rename(here.path(from), here.path(to)).unwrap();
    here.command("chat", 1, || {
        for (from, to) in [("a", "t"), ("b", "a"), ("t", "b")] {
            rename(from, to);
        }
        for (from, to) in [("z", "w"), ("y", "z"), ("x", "y"), ("w", "x")] {
            rename(from, to);
        }
    });
    assert_eq!(here.text("a").unwrap(), "b");
    here.command("chat", 2, || rename("a", "c"));
    let done = here.back("chat", 1);
    assert!(done.not_done.is_empty(), "{:?}", done.not_done);
    assert_eq!(here.all(), before);
}

#[test]
fn a_moved_file_is_not_put_over_another_one() {
    let here = Here::new();
    here.write("old", "the file");
    here.command("chat", 1, || {
        std::fs::rename(here.path("old"), here.path("new")).unwrap();
    });
    here.write("old", "by the person");
    let plan = here.plan("chat", 1);
    assert_eq!(line(&plan, "old").from, Some(Place::from(Path::new("new"))));
    assert_eq!(line(&plan, "old").doubt, Some(Doubt::Changed));
    here.back("chat", 1);
    assert_eq!(here.text("old").unwrap(), "by the person");
    assert_eq!(here.text("new").unwrap(), "the file");
}

#[test]
fn a_file_tool_saves_each_file_first() {
    let here = Here::new();
    here.write("a", "0");
    let (request, folder) = (here.request("chat", 1), here.folder());
    for (name, text) in [("a", "1"), ("a", "2"), ("new/deep/b", "1")] {
        request.before_change(&folder, Path::new(name)).unwrap();
        here.write(name, text);
        request.after_change(&folder, Path::new(name));
    }
    request.end();
    assert!(!here.records()[0].covers.whole);
    let done = here.back("chat", 1);
    assert!(done.not_done.is_empty(), "{:?}", done.not_done);
    assert_eq!(here.text("a").unwrap(), "0");
    assert!(!here.path("new").exists());
}

/// A command left running goes on after the reply. What changes then may as well be the person's.
#[test]
fn what_changes_after_the_reply_is_not_the_requests() {
    let here = Here::new();
    here.write("early", "0");
    here.write("late", "0");
    let request = here.request("chat", 1);
    request.before_command(&here.folder()).unwrap();
    here.write("early", "1");
    request.end();
    here.write("late", "1");
    here.command("chat", 2, || here.write("later", "2"));
    let plan = here.plan("chat", 1);
    assert_eq!(line(&plan, "early").doubt, None);
    assert_eq!(line(&plan, "later").doubt, None);
    // The second request found it as it is, and changed nothing there.
    let late = plan
        .lines
        .iter()
        .find(|l| l.place == Place::from(Path::new("late")));
    assert!(late.is_none_or(|l| l.doubt == Some(Doubt::Changed)));
    here.back("chat", 1);
    assert_eq!(here.text("early").unwrap(), "0");
    assert_eq!(here.text("late").unwrap(), "1");
}

/// What leads out of the folder is not followed: neither when it is saved, nor when a link takes
/// the place of a folder before going back.
#[test]
fn nothing_outside_the_folder_is_read_or_changed() {
    let here = Here::new();
    let outside = here.base.join("outside");
    std::fs::write(outside.join("kept"), "not of this folder").unwrap();
    symlink(&outside, here.path("out")).unwrap();
    here.write("sub/kept", "inside");
    here.write("sub/gone", "inside");
    here.command("chat", 1, || {
        std::fs::remove_file(here.path("out")).unwrap();
        here.write("sub/kept", "changed");
        std::fs::remove_file(here.path("sub/gone")).unwrap();
        here.write("sub/made", "new");
    });
    std::fs::write(outside.join("made"), "not of this folder").unwrap();
    let was = all(&outside);
    let every = here.sure("chat", 1);
    std::fs::rename(here.path("sub"), here.path("moved")).unwrap();
    symlink(&outside, here.path("sub")).unwrap();
    assert!(here.back_at("chat", 1, &every).is_err());
    assert_eq!(all(&outside), was);
    std::fs::remove_file(here.path("sub")).unwrap();
    std::fs::rename(here.path("moved"), here.path("sub")).unwrap();
    here.back("chat", 1);
    assert_eq!(here.path("out").read_link().unwrap(), outside);
    assert_eq!(here.text("sub/gone").unwrap(), "inside");
    assert_eq!(all(&outside), was);
}

/// The same while the files are being put back: at each opening, a folder on the way becomes a
/// link that leads out.
#[test]
fn a_folder_swapped_while_going_back_leads_nowhere_else() {
    for at in 1.. {
        let here = Here::new();
        let outside = here.base.join("outside");
        for name in ["a", "b", "c"] {
            here.write(&format!("sub/{name}"), "inside");
            std::fs::write(outside.join(name), "not of this folder").unwrap();
        }
        here.command("chat", 1, || {
            here.write("sub/a", "changed");
            std::fs::remove_file(here.path("sub/b")).unwrap();
            here.write("sub/d", "new");
        });
        std::fs::write(outside.join("d"), "not of this folder").unwrap();
        let was = all(&outside);
        let every = here.sure("chat", 1);
        let (sub, aside, link) = (here.path("sub"), here.path("aside"), outside.clone());
        let count = std::rc::Rc::new(std::cell::Cell::new(0));
        let counted = count.clone();
        let changing = crate::support::folder::testing::before_opening(move |_| {
            counted.set(counted.get() + 1);
            if counted.get() == at {
                std::fs::rename(&sub, &aside).unwrap();
                symlink(&link, &sub).unwrap();
            }
        });
        let _ = here.back_at("chat", 1, &every);
        drop(changing);
        assert_eq!(all(&outside), was, "at the opening {at}");
        if count.get() < at {
            assert!(at > 20, "{at}");
            return;
        }
    }
}

#[test]
fn a_file_that_cannot_be_read_stops_the_picture() {
    let here = Here::new();
    here.write("a", "0");
    here.write("locked", "0");
    std::fs::set_permissions(here.path("locked"), Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(here.path("locked")).is_ok() {
        return; // The administrator reads everything.
    }
    let request = here.request("chat", 1);
    let told = request.before_command(&here.folder());
    assert_eq!(told, Err(NotSaved::Unreadable("locked".into())));
    assert_eq!(request.before_command(&here.folder()), told);
    request.end();
    assert!(here.plan("chat", 1).unseen);
}

#[test]
fn over_the_limits_there_is_no_picture_but_files_are_saved() {
    let mut here = Here::new();
    for name in ["a", "b", "c"] {
        here.write(name, "0000");
    }
    for (files, bytes, file) in [(2, 100, 100), (10, 11, 100), (10, 100, 3)] {
        here.settings.limits = picture::Limits { files, bytes, file };
        let request = here.request("chat", 1);
        let told = request.before_command(&here.folder());
        assert_eq!(told, Err(NotSaved::FolderTooBig));
        let told = request.before_change(&here.folder(), Path::new("a"));
        let expected = match file {
            3 => Err(NotSaved::FileTooBig),
            _ => Ok(()),
        };
        assert_eq!(told, expected);
    }
}

#[test]
fn a_repository_too_big_with_what_git_ignores_leaves_those_folders_out() {
    let mut here = Here::new();
    let git = cortex_machines::task_shell::host_git_at(here.base.join("folder"))
        .args(["init", "-q"])
        .status();
    if !git.is_ok_and(|git| git.success()) {
        return;
    }
    here.write(".gitignore", "built/\n.env\n");
    here.write(".env", "kept");
    here.write("src/a", "0");
    for i in 0..60 {
        here.write(&format!("built/{i}"), "0");
    }
    here.settings.limits.files = 59;
    here.command("chat", 1, || {
        std::fs::remove_file(here.path(".env")).unwrap();
        here.write("built/0", "1");
        here.write("src/a", "1");
    });
    let plan = here.plan("chat", 1);
    let left_out: Vec<_> = plan.left_out.iter().map(|place| place.0.clone()).collect();
    assert_eq!(left_out, [PathBuf::from("built")]);
    here.back("chat", 1);
    assert_eq!(here.text(".env").unwrap(), "kept");
    assert_eq!(here.text("src/a").unwrap(), "0");
    assert_eq!(here.text("built/0").unwrap(), "1");
}

#[test]
fn without_room_nothing_is_kept_and_nothing_changes() {
    let mut here = Here::new();
    here.write("a", "0000000000");
    here.settings.keeping.bytes = 5;
    let request = here.request("chat", 1);
    let (folder, a) = (here.folder(), Path::new("a"));
    assert_eq!(request.before_change(&folder, a), Err(NotSaved::NoRoom));
    assert_eq!(request.before_command(&folder), Err(NotSaved::NoRoom));
    assert_eq!(here.copies().len(), 0);
    // One yes covers the rest of this request, and no other.
    use crate::tools::session_scope::{Saving, Unsaved};
    assert_eq!(request.try_change(&folder, a), Err(Unsaved::NoRoom));
    assert!(!request.goes_on());
    request.go_on();
    assert!(request.goes_on() && !here.request("chat", 2).goes_on());
    here.settings.keeping.bytes = 1_000_000;
    here.command("chat", 2, || here.write("a", "11111"));
    let n = here.records().last().unwrap().n;
    here.settings.keeping.free = u64::MAX;
    let told = here.back_at("chat", n, &picked(&["a"]));
    assert!(matches!(told, Err(NotSaved::NoRoom)));
    assert_eq!(here.all().len(), 1);
    assert_eq!(here.text("a").unwrap(), "11111");
}

/// Cortex's own data can be inside the person's folder: no picture has it, and going back leaves it.
#[test]
fn cortexs_own_data_in_the_folder_is_left_out() {
    let here = Here::new();
    here.write("a", "0");
    here.write("own/chat/settings.json", "{}");
    let data = here.path("own");
    let request = |turn| {
        let own = vec![data.clone()];
        let never = Box::new(|| false);
        Request::new(data.clone(), own, "chat".into(), turn, here.settings, never)
    };
    let folder = here.folder();
    let one = request(1);
    one.before_command(&folder).unwrap();
    here.write("a", "1");
    here.write("own/chat/settings.json", "{\"new\":1}");
    one.end();
    let plan = plan_for(&data, &folder, "chat", 1).unwrap();
    let names: Vec<_> = plan.lines.iter().map(|line| line.path.0.clone()).collect();
    assert_eq!(names, [Path::new("a")]);
}

/// Saving a folder never holds up the rest of the app, such as a reply in another chat: here both
/// have one thread between them.
#[tokio::test]
async fn the_app_goes_on_while_a_folder_is_saved() {
    use crate::tools::session_scope::{RootOrigin, Saves, ScopedRoot, SessionScope};
    let here = Here::new();
    for i in 0..10_000 {
        std::fs::write(here.path(&i.to_string()), i.to_string()).unwrap();
    }
    let root = ScopedRoot {
        folder: here.folder(),
        write: true,
        shell: true,
        origin: RootOrigin::ChatFolder,
    };
    let scope = SessionScope {
        roots: vec![root],
        saves: Some(Saves(std::sync::Arc::new(here.request("chat", 1)))),
        ..SessionScope::global()
    };
    let mut steps = 0;
    let saving = crate::tools::connectors::bash::save_before(&scope);
    tokio::pin!(saving);
    loop {
        tokio::select! {
            () = &mut saving => break,
            () = tokio::time::sleep(std::time::Duration::from_millis(1)) => steps += 1,
        }
    }
    assert_eq!(here.copies().len(), 10_000);
    assert!(steps > 20, "{steps}");
}

/// Stopping the reply stops the picture, and nothing of it is a restore point.
#[test]
fn a_picture_that_is_stopped_is_none() {
    let here = Here::new();
    for i in 0..50 {
        here.write(&i.to_string(), &i.to_string());
    }
    let looks = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = looks.clone();
    let request = Request::new(
        here.data(),
        Vec::new(),
        "chat".into(),
        1,
        here.settings,
        Box::new(move || counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst) > 20),
    );
    let told = request.before_command(&here.folder());
    assert_eq!(told, Err(NotSaved::Stopped));
    request.end();
    assert!(looks.load(std::sync::atomic::Ordering::SeqCst) < 40);
    assert!(here.records().iter().all(|r| r.changes.is_empty()));
    assert_eq!(here.copies().len(), 0);
}

#[test]
fn the_oldest_records_go_first_and_copies_nobody_needs_with_them() {
    let mut here = Here::new();
    here.settings.keeping.per_chat = 2;
    here.write("a", "0");
    for turn in 1..=4 {
        here.command("chat", turn, || here.write("a", &turn.to_string()));
    }
    here.command("other", 1, || here.write("b", "of the other chat"));
    // One that changed nothing leaves no record.
    here.command("chat", 5, || {});
    let left: Vec<_> = here.records().iter().map(|r| r.n).collect();
    assert_eq!(left, [3, 4, 5]);
    let copies = here.copies().len();
    assert_eq!(copies, 4, "what 3 found, what it left, what 4 left and b");
    here.back("chat", 3);
    assert_eq!(here.text("a").unwrap(), "2");
}

#[test]
fn a_damaged_record_does_not_stop_the_others() {
    let here = Here::new();
    here.write("a", "0");
    here.command("chat", 1, || here.write("a", "1"));
    here.command("chat", 2, || here.write("a", "2"));
    let damaged = here.records()[0].dir().to_path_buf();
    for step in std::fs::read_dir(&damaged).unwrap() {
        std::fs::write(step.unwrap().path(), "{").unwrap();
    }
    here.command("chat", 3, || here.write("a", "3"));
    assert!(!damaged.exists());
    here.back("chat", 2);
    assert_eq!(here.text("a").unwrap(), "1");
}

/// A crash of the computer, or another program, can take a copy away. Then nothing is put back,
/// not even the start of a file, and the next picture keeps the file again.
#[test]
fn a_copy_that_is_missing_or_cut_short_is_not_put_back() {
    let here = Here::new();
    here.write("a", "what was here first");
    here.write("b", "0");
    here.command("chat", 1, || {
        here.write("a", "1");
        here.write("b", "1");
    });
    let was = here.all();
    let every = here.sure("chat", 1);
    let copies = here.copies();
    let long = copies
        .iter()
        .find(|copy| copy.metadata().unwrap().len() > 2);
    let (copy, whole) = (long.unwrap(), std::fs::read(long.unwrap()).unwrap());
    let ends: [&dyn Fn(); 3] = [
        &|| std::fs::remove_file(copy).unwrap(),
        &|| std::fs::write(copy, &whole[..5]).unwrap(),
        // Its length is right and what it holds is not.
        &|| std::fs::write(copy, vec![b'x'; whole.len()]).unwrap(),
    ];
    for (i, end) in ends.iter().enumerate() {
        end();
        assert_eq!(here.plan("chat", 1).damaged, i < 2);
        assert!(here.back_at("chat", 1, &every).is_err(), "{i}");
        assert_eq!(here.all(), was, "{i}");
    }
    std::fs::write(copy, &whole).unwrap();
    here.back("chat", 1);
    assert_eq!(here.text("a").unwrap(), "what was here first");
    // The last picture says that there is a copy of it, which is gone.
    here.command("chat", 2, || {});
    std::fs::remove_file(copy).unwrap();
    let n = here.records().last().map_or(1, |r| r.n + 1);
    here.command("chat", 3, || here.write("a", "3"));
    here.back("chat", n);
    assert_eq!(here.text("a").unwrap(), "what was here first");
}

#[test]
fn only_the_persons_account_reads_the_copies() {
    let here = Here::new();
    here.write("a", "0");
    here.command("chat", 1, || here.write("a", "1"));
    for entry in walkdir::WalkDir::new(here.data().join("chat/restore-points")) {
        let entry = entry.unwrap();
        let mode = entry.metadata().unwrap().mode() & 0o777;
        let expected = match entry.file_type().is_dir() {
            true => 0o700,
            false => 0o600,
        };
        assert_eq!(mode, expected, "{}", entry.path().display());
    }
}

/// Neither a name nor a content is readable in the data folder.
#[test]
fn sealed_records_and_copies_tell_nothing() {
    if !crate::chat::audit::isolated("sealed_records_and_copies_tell_nothing") {
        return;
    }
    let here = Here::new();
    at_rest::enable_with(&here.data(), [3; 32]).unwrap();
    here.write("a-telling-name", "a telling content");
    here.command("chat", 1, || {
        here.write("a-telling-name", "another telling content");
    });
    let mut files = 0;
    for entry in walkdir::WalkDir::new(here.data().join("chat/restore-points")) {
        let entry = entry.unwrap();
        assert!(!entry.path().to_string_lossy().contains("telling"));
        if entry.file_type().is_file() {
            files += 1;
            let bytes = std::fs::read(entry.path()).unwrap();
            assert!(bytes.starts_with(at_rest::MAGIC));
            assert!(!bytes.windows(7).any(|part| part == b"telling"));
        }
    }
    assert!(files >= 5, "{files}");
    // The next request reads the last picture and the copies, half of them converted.
    at_rest::disable_and_hold(&here.data()).unwrap();
    let some = std::cell::Cell::new(0);
    let stopped = || some.replace(some.get() + 1) == 1;
    assert_eq!(at_rest::convert_apart(&here.data(), &stopped).unwrap(), 1);
    assert_eq!(at_rest::status(&here.data()).converting, 1);
    here.command("chat", 2, || here.write("new", "2"));
    here.back("chat", 1);
    assert_eq!(here.text("a-telling-name").unwrap(), "a telling content");
    assert!(here.text("new").is_none());
    at_rest::enable_with(&here.data(), [3; 32]).unwrap();
    at_rest::convert_apart(&here.data(), &|| false).unwrap();
    for copy in here.copies() {
        assert!(std::fs::read(copy).unwrap().starts_with(at_rest::MAGIC));
    }
    // Without the key nothing is saved, and nothing is written in the clear.
    at_rest::unlock(here.data(), None);
    let told = here.request("chat", 2).before_command(&here.folder());
    assert!(matches!(told, Err(NotSaved::Failed(_))), "{told:?}");
}

/// A move keeps no copy, whatever the size of the file.
#[test]
fn many_moves_copy_nothing_and_go_back() {
    let here = Here::new();
    let name = |i: usize| (format!("{i}.txt"), format!("sorted/{i}.md"));
    for i in 0..500 {
        here.write(&name(i).0, &format!("text {i}"));
    }
    let big = std::fs::File::create(here.path("0.txt")).unwrap();
    big.set_len(here.settings.limits.file + 1).unwrap();
    let before = here.all();
    let moves: Vec<_> = (0..500)
        .map(name)
        .map(|(from, to)| (PathBuf::from(from), PathBuf::from(to)))
        .collect();
    let (request, folder) = (here.request("chat", 1), here.folder());
    request.before_moves(&folder, &moves).unwrap();
    std::fs::create_dir(here.path("sorted")).unwrap();
    for (from, to) in &moves {
        std::fs::rename(
            here.base.join("folder").join(from),
            here.base.join("folder").join(to),
        )
        .unwrap();
    }
    Saving::after_moves(&request, &folder, &moves);
    request.end();
    let copies: Vec<_> = here.records()[0].copies().map(str::to_owned).collect();
    assert!(copies.is_empty(), "{copies:?}");
    let done = here.back("chat", 1);
    assert!(done.not_done.is_empty(), "{:?}", done.not_done);
    assert_eq!(here.all(), before);
}

/// The file that was only moved is copied once something is about to change it.
#[test]
fn a_moved_file_that_then_changes_goes_back_whole() {
    let file = |here: &Here, request: &Request, change: &dyn Fn()| {
        let to = Path::new("b");
        request.before_change(&here.folder(), to).unwrap();
        change();
        request.after_change(&here.folder(), to);
    };
    for (later, how) in [(false, 0), (false, 1), (false, 2), (true, 0), (true, 1)] {
        let here = Here::new();
        here.write("a", "0");
        let mut request = here.request("chat", 1);
        let moves = [(PathBuf::from("a"), PathBuf::from("b"))];
        request.before_moves(&here.folder(), &moves).unwrap();
        std::fs::rename(here.path("a"), here.path("b")).unwrap();
        Saving::after_moves(&request, &here.folder(), &moves);
        if later {
            request.end();
            request = here.request("chat", 2);
        }
        match how {
            0 => file(&here, &request, &|| here.write("b", "1")),
            1 => file(&here, &request, &|| {
                std::fs::remove_file(here.path("b")).unwrap()
            }),
            _ => {
                request.before_command(&here.folder()).unwrap();
                here.write("b", "by a command");
            }
        }
        request.end();
        let done = here.back("chat", 1);
        assert!(done.not_done.is_empty(), "{:?}", done.not_done);
        assert_eq!(here.text("a").as_deref(), Some("0"), "{later} {how}");
        assert!(here.text("b").is_none(), "{later} {how}");
    }
}

/// Moves `a` to `b` in a request and writes that down.
fn moved(here: &Here, request: &Request, from: &str, to: &str) {
    let moves = [(PathBuf::from(from), PathBuf::from(to))];
    request.before_moves(&here.folder(), &moves).unwrap();
    std::fs::rename(here.path(from), here.path(to)).unwrap();
    Saving::after_moves(request, &here.folder(), &moves);
}

/// What the person writes in a file that was only moved has no copy, and neither has what was in
/// it: a delete is not one that can be undone.
#[test]
fn a_moved_file_that_something_else_changed_is_not_said_to_be_saved() {
    for again in [false, true] {
        let here = Here::new();
        here.write("a", "0");
        let (request, folder) = (here.request("chat", 1), here.folder());
        moved(&here, &request, "a", "b");
        here.write("b", "by the person");
        let last = if again { "c" } else { "b" };
        if again {
            moved(&here, &request, "b", "c");
        }
        let files = [PathBuf::from(last)];
        assert!(Saving::try_changes(&request, &folder, &files).is_err());
        assert!(Saving::try_command(&request, &folder).is_err());
        // A file that the person puts where another one was.
        here.write("a", "new");
        let files = [PathBuf::from("a")];
        assert!(Saving::try_changes(&request, &folder, &files).is_err());
    }
}

/// What the request itself wrote and then moved can go: there is nothing of the person's in it.
#[test]
fn a_file_the_request_made_and_moved_asks_nothing() {
    let here = Here::new();
    let (request, folder) = (here.request("chat", 1), here.folder());
    let new = [PathBuf::from("new")];
    request.before_changes(&folder, &new).unwrap();
    here.write("new", "1");
    request.after_change(&folder, Path::new("new"));
    assert_eq!(Saving::try_changes(&request, &folder, &new), Ok(()));
    moved(&here, &request, "new", "other");
    let files = [PathBuf::from("other")];
    assert_eq!(Saving::try_changes(&request, &folder, &files), Ok(()));
    assert_eq!(Saving::try_command(&request, &folder), Ok(()));
}

#[test]
fn without_a_file_number_two_files_are_never_taken_for_one() {
    let here = Here::new();
    here.write("a", "0");
    let mut marks = Marks::of(&here.path("a").metadata().unwrap());
    if marks.number != 0 {
        assert!(marks.is_same_file_elsewhere(&marks.clone()));
    }
    marks.number = 0;
    assert!(marks.is_same_file(&marks.clone()) && !marks.is_same_file_elsewhere(&marks.clone()));
}

#[test]
fn a_repository_inside_is_found_in_each_of_its_layouts() {
    let base = tempfile::tempdir().unwrap();
    let make = |name: &str, places: &[&str]| {
        for place in places {
            std::fs::create_dir_all(base.path().join(name).join(place)).unwrap();
        }
        holds_repository(&base.path().join(name))
    };
    assert!(!make(
        "own",
        &[".git/objects", ".git/refs", ".git/HEAD", "src"]
    ));
    assert!(!make("part", &["a/HEAD", "a/objects", "b/refs"]));
    assert!(make("deep", &[".git", "a/b/.git"]));
    assert!(make("bare", &["a/HEAD", "a/objects", "a/refs"]));
    assert!(make("linked", &["a/HEAD", "a/commondir"]));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Nothing in it is a folder: only the look at the names themselves can tell.
        make("names", &["a"]);
        let names = base.path().join("names/a");
        std::fs::write(names.join("HEAD"), "").unwrap();
        std::fs::write(names.join("commondir"), "").unwrap();
        std::fs::set_permissions(&names, std::fs::Permissions::from_mode(0o400)).unwrap();
        assert!(holds_repository(&base.path().join("names")));
        std::fs::set_permissions(&names, std::fs::Permissions::from_mode(0o700)).unwrap();

        make("closed", &["a/b"]);
        let closed = base.path().join("closed/a");
        // Its names can be read, and nothing of what they are.
        for mode in [0o400, 0o000] {
            std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(mode)).unwrap();
            // Who may read everything has nothing closed.
            if closed.join("b").symlink_metadata().is_err() {
                assert!(holds_repository(&base.path().join("closed")), "{mode:o}");
            }
        }
        std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
}
