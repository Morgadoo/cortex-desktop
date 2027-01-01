use std::fs;
use std::io::Write as _;
use std::path::PathBuf;

use super::*;
use crate::chat::code::Repo;

const NOW: &str = "2026-12-15T12:00:00Z";
const SAMPLE: &str = "\
nevil-pad\tM|MAL-2026-1|*
nleft\tVh|GHSA-a|<1.2.5|CVE-2026-1|Slow matching";

/// A data folder with one repository, `shop`, and a list that came with the app.
struct World {
    base: tempfile::TempDir,
}

impl World {
    fn new() -> Self {
        let world = Self {
            base: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(world.repository()).unwrap();
        world.add("shop", &world.repository());
        fs::write(world.included(), list("2026-12-03", SAMPLE)).unwrap();
        world
    }

    fn root(&self) -> PathBuf {
        self.base.path().canonicalize().unwrap()
    }

    fn config(&self) -> PathBuf {
        self.root().join("config")
    }

    fn repository(&self) -> PathBuf {
        self.root().join("shop")
    }

    fn included(&self) -> PathBuf {
        self.root().join("package-list.gz")
    }

    fn add(&self, id: &str, path: &Path) {
        let mut repos = list_repos(&self.config());
        repos.push(Repo {
            id: id.into(),
            path: path.to_string_lossy().into_owned(),
            name: id.into(),
            default_branch: None,
            remote: None,
            added_at: NOW.parse().unwrap(),
            approved_config: None,
            skip_dependencies: false,
            check: None,
        });
        store::write_json(&store::chat_dir(&self.config()).join("repos.json"), &repos).unwrap();
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.repository().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn report(&self) -> PackagesReport {
        report(&self.config(), Some(&self.included()), NOW.parse().unwrap())
    }

    fn shop(&self) -> RepositoryPackages {
        self.report().repositories.remove(0)
    }
}

fn list(date: &str, rows: &str) -> Vec<u8> {
    let count = rows.lines().count();
    let text =
        format!("cortex-package-list\t2\t{date}T00:00:00Z\t{count}\t{count}\tattacks\n{rows}\n");
    let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    out.write_all(text.as_bytes()).unwrap();
    out.finish().unwrap()
}

/// A `package-lock.json` of these packages, all asked for by its own folder.
fn npm(packages: &[(&str, &str)]) -> String {
    let asked: serde_json::Map<_, _> = packages
        .iter()
        .map(|(name, _)| (name.to_string(), "*".into()))
        .collect();
    let mut places = serde_json::Map::new();
    places.insert("".into(), serde_json::json!({ "dependencies": asked }));
    for (name, version) in packages {
        let place = format!("node_modules/{name}");
        places.insert(place, serde_json::json!({ "version": version }));
    }
    serde_json::json!({ "lockfileVersion": 3, "packages": places }).to_string()
}

const ASKS: &str = r#"{"dependencies": {"left": "1"}}"#;

fn why(shop: &RepositoryPackages) -> Vec<(&str, WhyNotKnown)> {
    let not_known = shop.not_known.iter();
    not_known
        .map(|n| (n.file.as_str(), n.why.clone()))
        .collect()
}

#[test]
fn a_reported_version_is_found_with_no_connection() {
    let world = World::new();
    world.write("package.json", ASKS);
    world.write(
        "package-lock.json",
        &npm(&[("left", "1.0.0"), ("fine", "2.0.0")]),
    );
    world.write("tools/uv.lock", "version = 1\npackage = []\n");
    world.write(
        "engine/Cargo.lock",
        "version = 4\n[[package]]\nname = \"left\"\nversion = \"1.0.0\"\n\
         source = \"registry+https://github.com/rust-lang/crates.io-index\"\n",
    );
    let report = world.report();
    let ListState::Ready { info, days } = &report.list else {
        panic!("no list");
    };
    assert_eq!((info.packages, *days), (2, 12));
    let shop = &report.repositories[0];
    assert_eq!(shop.standing, Standing::Reported);
    let said: Vec<_> = shop
        .packages
        .iter()
        .map(|p| {
            (
                p.package.ecosystem,
                p.package.name.as_str(),
                p.findings.len(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            (Ecosystem::Npm, "fine", 0),
            (Ecosystem::Npm, "left", 1),
            (Ecosystem::CratesIo, "left", 0),
        ]
    );
    let left = &shop.packages[1];
    assert_eq!(left.package.chosen, Some(true));
    assert_eq!(left.files, ["package-lock.json"]);
    assert_eq!(left.corrected_by.as_deref(), Some("1.2.5"));
}

#[test]
fn nothing_reported_is_said_only_when_all_is_known() {
    let world = World::new();
    assert_eq!(world.shop().standing, Standing::NoPackages);
    world.write("package-lock.json", &npm(&[("fine", "1.0.0")]));
    assert_eq!(world.shop().standing, Standing::NothingReported);
    // Beside it, a file that is damaged: what is known is still there.
    world.write("web/yarn.lock", "not a lockfile");
    let shop = world.shop();
    assert_eq!(shop.standing, Standing::NotKnown);
    assert_eq!(shop.packages.len(), 1);
    let reason = Unread::UnknownLayout;
    assert_eq!(
        why(&shop),
        [("web/yarn.lock", WhyNotKnown::Unread { reason })]
    );
}

#[test]
fn a_package_that_cannot_be_compared_is_not_known() {
    let world = World::new();
    world.write(
        "requirements.txt",
        "left==1.0 --hash=sha256:a\nfine --hash=sha256:a\n",
    );
    let shop = world.shop();
    assert_eq!(shop.standing, Standing::NotKnown);
    assert_eq!(shop.packages[0].doubts, [Doubt::VersionNotKnown]);
    assert_eq!(why(&shop), []);
}

#[test]
fn a_project_without_a_lockfile_is_not_known() {
    let world = World::new();
    world.write("package.json", ASKS);
    let ecosystem = Ecosystem::Npm;
    let shop = world.shop();
    assert_eq!(shop.standing, Standing::NotKnown);
    assert_eq!(
        why(&shop),
        [("package.json", WhyNotKnown::NoLockfile { ecosystem })]
    );
    // A lockfile of another folder, or of another language, says nothing of this one.
    world.write("docs/package-lock.json", &npm(&[("fine", "1.0.0")]));
    world.write("Cargo.lock", "version = 4\n");
    assert_eq!(why(&world.shop()).len(), 1);
    // One that asks for nothing needs none.
    world.write("package.json", r#"{"type": "module"}"#);
    assert_eq!(world.shop().standing, Standing::NothingReported);
    world.write("bun.lock", "{}");
    let other = WhyNotKnown::OtherTool { ecosystem };
    assert_eq!(why(&world.shop()), [("bun.lock", other)]);
}

#[test]
fn a_folder_is_known_only_from_a_lockfile_that_has_it() {
    let world = World::new();
    let lock = npm(&[("fine", "1.0.0")]);
    let with_cart = lock.replacen(
        "\"packages\":{",
        "\"packages\":{\"packages/cart\":{\"version\":\"1.0.0\"},",
        1,
    );
    assert_ne!(lock, with_cart);
    world.write("package-lock.json", &with_cart);
    world.write("packages/cart/package.json", ASKS);
    assert_eq!(world.shop().standing, Standing::NothingReported);
    world.write("examples/demo/package.json", ASKS);
    let ecosystem = Ecosystem::Npm;
    let expected = (
        "examples/demo/package.json",
        WhyNotKnown::NoLockfile { ecosystem },
    );
    assert_eq!(why(&world.shop()), [expected]);
}

#[test]
fn requirements_by_other_names_are_read() {
    for file in ["requirements-dev.txt", "requirements/dev.txt"] {
        let world = World::new();
        world.write(file, "fine==1.0 --hash=sha256:a\n");
        assert_eq!(world.shop().standing, Standing::NothingReported, "{file}");
    }
}

#[test]
fn another_file_that_is_read_leaves_no_gap() {
    let world = World::new();
    world.write(
        "api/requirements.txt",
        "-r dev/requirements.txt\n-r more.txt\n",
    );
    world.write("api/dev/requirements.txt", "fine==1.0 --hash=sha256:a\n");
    let gap = Gap::OtherFile {
        name: "more.txt".into(),
    };
    let expected = ("api/requirements.txt", WhyNotKnown::LeftOut { gap });
    assert_eq!(why(&world.shop()), [expected]);
}

#[test]
fn what_tools_put_there_and_hidden_folders_are_passed_over() {
    let world = World::new();
    let evil = npm(&[("evil-pad", "1.0.0")]);
    for folder in ["node_modules/a", "target/package", ".cache"] {
        world.write(&format!("{folder}/package-lock.json"), &evil);
    }
    world.write("env/pyvenv.cfg", "");
    world.write("env/lib/package-lock.json", &evil);
    assert_eq!(world.shop().standing, Standing::NoPackages);
    world.write("deep/er/package-lock.json", &evil);
    assert_eq!(world.shop().standing, Standing::Reported);
}

#[test]
fn a_folder_too_deep_is_not_passed_over_in_silence() {
    let world = World::new();
    world.write("package-lock.json", &npm(&[("fine", "1.0.0")]));
    world.write(&("a/".repeat(12) + "a.txt"), "");
    assert_eq!(world.shop().standing, Standing::NothingReported);
    world.write(&("a/".repeat(13) + "a.txt"), "");
    assert_eq!(why(&world.shop()), [("", WhyNotKnown::NotAllSearched)]);
}

#[cfg(unix)]
#[test]
fn a_link_is_never_followed() {
    use std::os::unix::fs::symlink;
    let world = World::new();
    let outside = world.root().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(
        outside.join("package-lock.json"),
        npm(&[("evil-pad", "1.0.0")]),
    )
    .unwrap();
    symlink(&outside, world.repository().join("linked")).unwrap();
    assert_eq!(world.shop().standing, Standing::NoPackages);
    let file = world.repository().join("package-lock.json");
    symlink(outside.join("package-lock.json"), file).unwrap();
    let shop = world.shop();
    assert_eq!(shop.packages, []);
    assert_eq!(why(&shop), [("package-lock.json", WhyNotKnown::IsLink)]);
    // A manifest that is one: what it asks for is not known.
    symlink(
        outside.join("Cargo.toml"),
        world.repository().join("Cargo.toml"),
    )
    .unwrap();
    let ecosystem = Ecosystem::CratesIo;
    assert_eq!(
        why(&world.shop())[0],
        ("Cargo.toml", WhyNotKnown::NoLockfile { ecosystem })
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_file_changed_for_a_link_or_a_pipe_after_it_was_found_is_not_read() {
    let world = World::new();
    world.write("package-lock.json", &npm(&[("evil-pad", "1.0.0")]));
    let path = world.repository().join("package-lock.json");
    let folder = Folder::open(&world.repository()).unwrap();
    let (files, _) = find::find(&folder);
    fs::rename(&path, world.root().join("elsewhere")).unwrap();
    std::os::unix::fs::symlink(world.root().join("elsewhere"), &path).unwrap();
    assert!(find::read(&folder, &files[0]).is_err());
    fs::remove_file(&path).unwrap();
    let made = std::process::Command::new("mkfifo").arg(&path).status();
    assert!(made.unwrap().success());
    assert!(find::read(&folder, &files[0]).is_err());
}

#[test]
fn a_repository_that_is_gone_is_not_known() {
    let world = World::new();
    world.add("gone", &world.root().join("gone"));
    let gone = world.report().repositories.remove(1);
    assert_eq!(gone.standing, Standing::NotKnown);
    assert_eq!(why(&gone), [("", WhyNotKnown::FolderGone)]);
}

#[test]
fn without_a_list_nothing_is_said_to_be_fine() {
    let world = World::new();
    world.write("package-lock.json", &npm(&[("fine", "1.0.0")]));
    fs::remove_file(world.included()).unwrap();
    fs::create_dir(world.included()).unwrap();
    let reason = NoList::Damaged;
    assert_eq!(world.report().list, ListState::Missing { reason });
    let none = report(&world.config(), None, NOW.parse().unwrap());
    let reason = NoList::Missing;
    assert_eq!(none.list, ListState::Missing { reason });
    assert_eq!(none.repositories[0].standing, Standing::NotKnown);
    assert_eq!(none.repositories[0].packages.len(), 1);
}

#[test]
fn the_newest_list_that_can_be_read_is_used() {
    let world = World::new();
    world.write("package-lock.json", &npm(&[("fine", "1.0.0")]));
    let kept = world.config().join("chat/packages/list.gz");
    fs::create_dir_all(kept.parent().unwrap()).unwrap();
    let evil = "nfine\tM|MAL-2026-9|*";
    fs::write(&kept, list("2026-12-14", evil)).unwrap();
    assert_eq!(world.shop().standing, Standing::Reported);
    fs::write(&kept, list("2026-12-02", evil)).unwrap();
    assert_eq!(world.shop().standing, Standing::NothingReported);
    fs::write(&kept, "damaged").unwrap();
    assert_eq!(world.shop().standing, Standing::NothingReported);
}

/// The choices and the list are encrypted with the rest, so none of them is shown as a file that is
/// not; the caches of packages are outside the data folder. A list that came from elsewhere is not
/// used until the person says so.
#[test]
fn what_is_kept_of_packages_is_encrypted_with_the_rest() {
    use crate::chat::at_rest;
    if !crate::chat::audit::isolated("what_is_kept_of_packages_is_encrypted_with_the_rest") {
        return;
    }
    let world = World::new();
    world.write("package-lock.json", &npm(&[("fine", "1.0.0")]));
    let config = world.config();
    let kept = config.join("chat/packages/list.gz");
    let cached = world.root().join("cache/task-shell/projects/one/folder");
    for path in [&kept, &cached] {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
    }
    let reported = list("2026-12-14", "nfine\tM|MAL-2026-9|*");
    fs::write(&kept, &reported).unwrap();
    fs::write(&cached, "a project").unwrap();
    kept::STATE.save(&config, &kept::State::default()).unwrap();

    at_rest::enable_with(&config, [5; 32]).unwrap();
    for _ in 0..2 {
        let state = kept::STATE.path(&config);
        for path in [&kept, &state] {
            assert!(fs::read(path).unwrap().starts_with(at_rest::MAGIC));
        }
        assert_eq!(at_rest::status(&config).waiting, [""; 0]);
        assert_eq!(world.shop().standing, Standing::Reported);
        // The same once Cortex wrote them again.
        at_rest::write(&kept, &reported).unwrap();
        kept::STATE.save(&config, &kept::State::default()).unwrap();
    }
    assert_eq!(fs::read(&cached).unwrap(), b"a project");

    fs::write(&kept, &reported).unwrap();
    assert_eq!(world.shop().standing, Standing::NothingReported);
    assert_eq!(at_rest::status(&config).waiting, ["chat/packages/list.gz"]);
}

/// What is kept of the lockfiles has a limit.
#[test]
fn the_page_keeps_no_checksums_and_stops_where_there_is_too_much() {
    let world = World::new();
    let sums = r#"{"lockfileVersion": 3, "packages": {"node_modules/left": {"version": "1.0.0", "integrity": "sha512-a"}}}"#;
    world.write("package-lock.json", sums);
    let shop = world.shop();
    assert_eq!(shop.packages[0].package.checksums, [""; 0]);
    assert_eq!(shop.not_known, []);
    // The same packages again and again, each time with the name of a file that is long.
    let folder = vec!["x".repeat(250); 5].join("/");
    let many: String = (0..40_000).map(|n| format!("p{n}==1\n")).collect();
    let made = format!("# autogenerated by a test\n{many}");
    for n in 0..6 {
        world.write(&format!("{folder}/{n}/requirements.txt"), &made);
    }
    let shop = world.shop();
    let most = shop.packages.iter().map(|p| p.files.len()).max();
    assert!(most.is_some_and(|most| (3..6).contains(&most)), "{most:?}");
    let not_known = why(&shop);
    let too_much = not_known
        .iter()
        .filter(|(_, why)| *why == WhyNotKnown::NotAllSearched);
    assert!(too_much.count() > 0);
}

/// The room is one for all the repositories, and not one for each.
#[test]
fn a_repository_after_the_room_is_spent_says_that_not_all_was_looked_at() {
    let world = World::new();
    world.write("second/.keep", "");
    world.add("second", &world.repository().join("second"));
    let folder = vec!["x".repeat(250); 5].join("/");
    let many: String = (0..40_000).map(|n| format!("p{n}==1\n")).collect();
    let made = format!("# autogenerated by a test\n{many}");
    for n in 0..4 {
        world.write(&format!("{folder}/{n}/requirements.txt"), &made);
    }
    world.write(&format!("second/{folder}/requirements.txt"), &made);
    world.write("second/web/package-lock.json", &npm(&[("fine", "1.0.0")]));
    let report = world.report();
    let [_, second] = &report.repositories[..] else {
        panic!("two repositories");
    };
    // What still fits is read.
    assert_eq!(second.packages.len(), 1);
    assert_eq!(second.standing, Standing::NotKnown);
    let why = why(second);
    assert!(
        matches!(why[..], [(_, WhyNotKnown::NotAllSearched)]),
        "{why:?}"
    );
}

/// The folders of a workspace count as well.
#[test]
fn the_members_of_a_lockfile_take_room() {
    let world = World::new();
    let members = |n: usize| {
        let all: Vec<_> = (0..n).map(|n| format!("\"m{n}\":1")).collect();
        let all = all.join(",");
        format!(r#"{{"lockfileVersion": 3, "packages": {{"": {{}}, {all}}}}}"#)
    };
    world.write("package-lock.json", &members(1_000));
    assert_eq!(why(&world.shop()), []);
    world.write("package-lock.json", &members(700_000));
    let shop = world.shop();
    assert_eq!(
        why(&shop),
        [("package-lock.json", WhyNotKnown::NotAllSearched)]
    );
}

/// Also beside a lockfile that is good: what the project asks for was not seen.
#[test]
fn a_manifest_over_a_limit_is_never_all_good() {
    let world = World::new();
    world.write("package-lock.json", &npm(&[("fine", "1.0.0")]));
    world.write("package.json", "{}");
    assert_eq!(world.shop().standing, Standing::NothingReported);
    let spaces = |n: usize| format!("{{}}{}", " ".repeat(n - 2));
    world.write("package.json", &spaces(4 << 20));
    assert_eq!(world.shop().standing, Standing::NothingReported);
    world.write("package.json", &spaces((4 << 20) + 1));
    world.write("Cargo.lock", "version = 4\n");
    world.write("Cargo.toml", &"=".repeat(3_000_000));
    let shop = world.shop();
    assert_eq!(shop.standing, Standing::NotKnown);
    let unread = |reason| WhyNotKnown::Unread { reason };
    assert_eq!(
        why(&shop),
        [
            ("Cargo.toml", unread(Unread::TooMany)),
            ("package.json", unread(Unread::TooLarge)),
        ]
    );
}

/// Of too many files the first by path are read, whatever the disk gives first.
#[test]
fn the_files_that_are_read_are_the_first_by_path() {
    let world = World::new();
    let found = |world: &World| {
        let folder = Folder::open(&world.repository()).unwrap();
        let (files, whole) = find::find(&folder);
        (
            files.into_iter().map(|f| f.shown).collect::<Vec<_>>(),
            whole,
        )
    };
    // Made in an order that is neither.
    let mut all: Vec<String> = (0..600)
        .map(|n| format!("{:03}/requirements.txt", n * 7 % 600))
        .collect();
    for file in &all[..500] {
        world.write(file, "");
    }
    let (files, whole) = found(&world);
    assert!(whole && files.len() == 500 && files.is_sorted());
    for file in &all[500..] {
        world.write(file, "");
    }
    all.sort();
    all.truncate(500);
    assert_eq!(found(&world), (all, false));
}

/// Two names that are no text look the same, and are two files.
#[cfg(target_os = "linux")]
#[test]
fn two_files_that_are_shown_alike_are_both_found() {
    use std::os::unix::ffi::OsStrExt as _;
    let world = World::new();
    for name in [b"\xfe-requirements.txt", b"\xff-requirements.txt"] {
        let name = std::ffi::OsStr::from_bytes(name);
        fs::write(world.repository().join(name), "").unwrap();
    }
    let (files, _) = find::find(&Folder::open(&world.repository()).unwrap());
    assert_eq!(files.len(), 2);
}

/// More than is looked at, in folders with long paths: what is left out is the same each time.
#[test]
fn long_paths_take_the_room_of_several_and_the_order_is_by_name() {
    let long = vec!["x".repeat(250); 8].join("/");
    let made = |names: &mut dyn Iterator<Item = usize>| {
        let world = World::new();
        for n in names {
            world.write(&format!("{long}/{n:02}/requirements.txt"), "");
            for other in 0..1_000 {
                world.write(&format!("{long}/{n:02}/{other}"), "");
            }
        }
        let folder = Folder::open(&world.repository()).unwrap();
        let (files, whole) = find::find(&folder);
        assert!(!whole);
        files.into_iter().map(|f| f.shown).collect::<Vec<_>>()
    };
    let up = made(&mut (0..30));
    assert!((15..30).contains(&up.len()), "{}", up.len());
    assert_eq!(up, made(&mut (0..30).rev()));
}

/// The reports have a limit too.
#[test]
fn reports_stop_where_there_are_too_many() {
    let world = World::new();
    let reports: String = (0..500).map(|n| format!("\tV|A-{n}|*")).collect();
    fs::write(
        world.included(),
        list("2026-12-03", &format!("pleft{reports}")),
    )
    .unwrap();
    let versions = |n: usize| -> String {
        let lines = (0..n).map(|n| format!("left==1.{n}\n"));
        lines.fold("# autogenerated by a test\n".into(), |all, line| {
            all + &line
        })
    };
    world.write("requirements.txt", &versions(200));
    let shop = world.shop();
    assert_eq!((shop.packages.len(), shop.not_known.len()), (200, 0));
    world.write("requirements.txt", &versions(201));
    let shop = world.shop();
    assert_eq!(
        (shop.packages.len(), shop.standing),
        (200, Standing::Reported)
    );
    assert_eq!(why(&shop), [("", WhyNotKnown::NotAllSearched)]);
    // The reports of one repository leave less room for those of the next.
    world.write("requirements.txt", &versions(150));
    let other = world.root().join("other");
    fs::create_dir(&other).unwrap();
    fs::write(other.join("requirements.txt"), versions(150)).unwrap();
    world.add("other", &other);
    let report = world.report();
    let counts = report.repositories.iter().map(|r| r.packages.len());
    assert_eq!(counts.collect::<Vec<_>>(), [150, 50]);
    let other = &report.repositories[1];
    assert_eq!(why(other), [("", WhyNotKnown::NotAllSearched)]);
}

/// What the assistant can write says nothing of what the project had: only the last commit of the
/// main checkout does.
#[test]
fn only_the_last_commit_of_the_main_checkout_counts_as_what_a_project_had() {
    use cortex_packages::checksum::Checksum;
    let world = World::new();
    let main = world.repository();
    let git = |dir: &Path, args: &[&str]| {
        let mut git = std::process::Command::new("git");
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-C"]);
        let out = git.arg(dir).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
    };
    let had = |dir: &Path, name: &str| {
        let announced = Checksum::sha256(&"1".repeat(64)).unwrap();
        committed::committed(dir).has(Ecosystem::Npm, name, "1.0.0", &announced)
    };
    assert!(!had(&main, "first"));
    git(&main, &["init", "-q"]);
    world.write("web/package-lock.json", &npm(&[("first", "1.0.0")]));
    world.write(
        "node_modules/a/package-lock.json",
        &npm(&[("inside", "1.0.0")]),
    );
    #[cfg(unix)]
    std::os::unix::fs::symlink("web/package-lock.json", main.join("package-lock.json")).unwrap();
    git(&main, &["add", "-Af"]);
    git(&main, &["commit", "-qm", "first"]);
    let task = world.root().join("task");
    git(
        &main,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "task",
            task.to_str().unwrap(),
        ],
    );
    assert!(had(&main, "first") && had(&task, "first") && !had(&main, "inside"));
    // Written in the main checkout, staged there, written in the task, and committed there.
    world.write("web/package-lock.json", &npm(&[("written", "1.0.0")]));
    assert!(!had(&main, "written") && had(&main, "first"));
    git(&main, &["add", "-A"]);
    assert!(!had(&main, "written"));
    fs::write(
        task.join("web/package-lock.json"),
        npm(&[("chosen", "1.0.0")]),
    )
    .unwrap();
    assert!(!had(&task, "chosen"));
    git(&task, &["commit", "-qam", "task"]);
    assert!(!had(&task, "chosen") && had(&task, "first"));
    // Once the person has it in the main checkout, it is what the project had.
    git(&main, &["commit", "-qm", "second"]);
    assert!(had(&task, "written") && !had(&task, "first"));
    // A folder of the task is of the same project.
    assert!(had(&task.join("web"), "written"));
    // The two do not name each other any more: the task's branch, all that is left, is no answer.
    git(&task, &["commit", "-q", "--allow-empty", "-m", "more"]);
    assert!(git_says(&task).contains("web/package-lock.json"));
    let back = main.join(".git/worktrees/task/gitdir");
    let said = fs::read_to_string(&back).unwrap();
    fs::write(&back, "/nowhere/.git\n").unwrap();
    assert!(git_says(&task).contains("web/package-lock.json"));
    for name in ["first", "written", "chosen"] {
        assert!(!had(&task, name) && !had(&task.join("web"), name), "{name}");
    }
    assert!(had(&main, "written"));
    fs::write(&back, said).unwrap();
    assert!(had(&task, "written"));
}

fn git_says(dir: &Path) -> String {
    crate::chat::code::git(dir, &["ls-tree", "-r", "HEAD"]).unwrap_or_default()
}

/// It is all on this computer, so Private changes nothing of it, nor do settings that cannot be read.
#[test]
fn the_page_says_the_same_with_private_on() {
    let world = World::new();
    world.write("package.json", ASKS);
    world.write("package-lock.json", &npm(&[("left", "1.0.0")]));
    let before = world.report();
    assert_eq!(before.repositories[0].standing, Standing::Reported);
    crate::chat::egress::set_private(&world.config(), true);
    assert_eq!(world.report(), before);
    let settings = store::chat_dir(&world.config()).join("providers.json");
    fs::write(settings, "{ damaged").unwrap();
    assert!(crate::chat::egress::private_in(&world.config()));
    assert_eq!(world.report(), before);
}

/// In a partial clone Git fetches a file that is missing by itself, and asks no gate of the app.
#[test]
fn reading_what_a_project_had_makes_git_fetch_nothing() {
    use cortex_packages::checksum::Checksum;
    let world = World::new();
    let git = |dir: &Path, args: &[&str]| {
        let mut git = std::process::Command::new("git");
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-C"]);
        let out = git.arg(dir).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let main = world.repository();
    git(&main, &["init", "-q"]);
    for allow in ["uploadpack.allowFilter", "uploadpack.allowAnySHA1InWant"] {
        git(&main, &["config", allow, "true"]);
    }
    world.write("package-lock.json", &npm(&[("first", "1.0.0")]));
    git(&main, &["add", "-A"]);
    git(&main, &["commit", "-qm", "first"]);
    let (root, from) = (world.root(), format!("file://{}", main.display()));
    let options = ["clone", "-q", "--no-checkout", "--filter=blob:none"];
    git(&root, &[&options[..], &[&from, "partial"]].concat());
    let partial = root.join("partial");
    let missing = || {
        let all = ["rev-list", "--objects", "--all", "--missing=print"];
        let all = git(&partial, &all);
        all.lines().filter(|line| line.starts_with('?')).count()
    };
    assert_eq!(missing(), 1);
    let announced = Checksum::sha256(&"1".repeat(64)).unwrap();
    let had = committed::committed(&partial);
    assert!(!had.has(Ecosystem::Npm, "first", "1.0.0", &announced));
    assert_eq!(missing(), 1, "Git fetched it");
}
