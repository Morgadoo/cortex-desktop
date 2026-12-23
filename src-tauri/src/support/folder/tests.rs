use super::testing::before_opening;
use super::*;
use std::fs;

/// A folder to work in, beside one that is out of it.
fn places() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let base = tempfile::tempdir().unwrap();
    let real = base.path().canonicalize().unwrap();
    let (root, outside) = (real.join("folder"), real.join("outside"));
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::create_dir(&outside).unwrap();
    fs::write(root.join("sub/a.txt"), "in").unwrap();
    fs::write(outside.join("a.txt"), "out").unwrap();
    (base, root, outside)
}

fn text(held: &Held) -> String {
    io::read_to_string(held.read().unwrap()).unwrap()
}

#[test]
fn a_held_file_is_found_by_its_path_and_missing_ones_are_said_so() {
    let (_base, root, _) = places();
    let folder = Folder::open(&root).unwrap();
    let file = folder.hold(Path::new("sub/a.txt")).unwrap();
    assert!(file.is_file());
    assert_eq!(text(&file), "in");
    let missing = folder.hold(Path::new("sub/b.txt")).err().unwrap();
    assert_eq!(missing.kind(), io::ErrorKind::NotFound);
    assert!(!is_link(&missing));
    assert_eq!(folder.path_of(Path::new("")), root);
    assert!(folder
        .hold(Path::new(""))
        .unwrap()
        .metadata()
        .unwrap()
        .is_dir());
}

#[test]
fn a_single_file_can_be_the_folder() {
    let (_base, root, _) = places();
    let folder = Folder::open(&root.join("sub/a.txt")).unwrap();
    assert_eq!(text(&folder.hold(Path::new("")).unwrap()), "in");
    assert_eq!(folder.walk(Path::new(""), |_| true).count(), 1);
}

#[cfg(unix)]
#[test]
fn a_link_on_the_way_is_refused_as_one() {
    let (_base, root, outside) = places();
    std::os::unix::fs::symlink(&outside, root.join("away")).unwrap();
    std::os::unix::fs::symlink(outside.join("a.txt"), root.join("file")).unwrap();
    let folder = Folder::open(&root).unwrap();
    for path in ["away", "away/a.txt", "away/new", "file"] {
        let refused = folder.hold(Path::new(path)).err().unwrap();
        assert!(is_link(&refused), "{path}: {refused}");
        // The way in without `openat2` says the same.
        let refused = by_name(Some(&root), Path::new(path), false).err().unwrap();
        assert!(is_link(&refused), "{path} by name: {refused}");
    }
    let refused = folder.make_folders(Path::new("away/new")).err().unwrap();
    assert!(is_link(&refused));
    assert!(is_link(&Folder::open(&root.join("away")).err().unwrap()));
}

#[test]
fn opening_by_name_finds_the_same_files() {
    let (_base, root, _) = places();
    let file = by_name(Some(&root), Path::new("sub/a.txt"), false).unwrap();
    assert_eq!(text(&file), "in");
    file.rewrite(b"new").unwrap();
    assert_eq!(fs::read_to_string(root.join("sub/a.txt")).unwrap(), "new");
    assert!(by_name(Some(&root), Path::new(""), true).is_ok());
    assert!(by_name(None, &root, true).is_ok());
    let kind = |path: &str, folder| {
        by_name(Some(&root), Path::new(path), folder)
            .err()
            .unwrap()
            .kind()
    };
    assert_eq!(kind("sub/b.txt", false), io::ErrorKind::NotFound);
    assert_eq!(kind("sub/a.txt", true), io::ErrorKind::NotADirectory);
}

#[test]
fn a_held_file_stays_the_same_one_under_another_name() {
    let (_base, root, _) = places();
    let folder = Folder::open(&root).unwrap();
    let name = Path::new("sub/a.txt");
    let file = folder.hold(name).unwrap();
    assert!(folder.still_has(name, &file));
    fs::rename(root.join(name), root.join("moved.txt")).unwrap();
    assert!(!folder.still_has(name, &file), "nothing is there");
    fs::write(root.join(name), "another").unwrap();
    #[cfg(target_os = "linux")]
    {
        assert!(!folder.still_has(name, &file), "another file is there");
        file.rewrite(b"held").unwrap();
        assert_eq!(fs::read_to_string(root.join("moved.txt")).unwrap(), "held");
        assert_eq!(fs::read_to_string(root.join(name)).unwrap(), "another");
    }
}

#[test]
fn folders_are_made_where_they_are_missing() {
    let (_base, root, _) = places();
    let folder = Folder::open(&root).unwrap();
    let made = folder.make_folders(Path::new("sub/x/y")).unwrap();
    made.create("new.txt".as_ref(), b"new").unwrap();
    assert_eq!(
        fs::read_to_string(root.join("sub/x/y/new.txt")).unwrap(),
        "new"
    );
    let again = folder.make_folders(Path::new("sub/x/y")).unwrap();
    let taken = again.create("new.txt".as_ref(), b"other").unwrap_err();
    assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists);
    assert!(folder.make_folders(Path::new("sub/a.txt/z")).is_err());
}

#[test]
fn removing_a_file_takes_the_folders_it_leaves_empty() {
    let (_base, root, _) = places();
    fs::create_dir_all(root.join("sub/x/y")).unwrap();
    fs::write(root.join("sub/x/y/one"), "").unwrap();
    let folder = Folder::open(&root).unwrap();
    folder.remove_file(Path::new("sub/x/y/one")).unwrap();
    assert!(!root.join("sub/x").exists());
    assert!(root.join("sub/a.txt").exists());
    // Nothing there, and nowhere for it to be.
    folder.remove_file(Path::new("sub/x/y/one")).unwrap();
    folder.remove_file(Path::new("sub/a.txt/one")).unwrap();
    folder.remove_file(Path::new("sub/a.txt")).unwrap();
    assert!(root.exists() && !root.join("sub").exists());
}

#[cfg(unix)]
#[test]
fn a_walk_gives_folders_first_and_does_not_follow_links() {
    let (_base, root, outside) = places();
    fs::create_dir(root.join("skipped")).unwrap();
    fs::write(root.join("skipped/b.txt"), "").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("away")).unwrap();
    let folder = Folder::open(&root).unwrap();
    let found: Vec<Entry> = folder
        .walk(Path::new(""), |e| !e.relative.ends_with("skipped"))
        .collect();
    let names: Vec<String> = found
        .iter()
        .map(|e| e.relative.display().to_string())
        .collect();
    assert_eq!(names[0], "");
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(sorted, ["", "away", "sub", "sub/a.txt"]);
    let at = |name: &str| names.iter().position(|n| n == name).unwrap();
    assert_eq!(at("sub/a.txt"), at("sub") + 1);
    assert_eq!(found[at("sub/a.txt")].depth, 2);
    assert!(found[at("away")].kind.is_symlink());
}

/// The folder a path goes through becomes a link to another place just before each opening.
#[cfg(target_os = "linux")]
#[test]
fn a_folder_replaced_by_a_link_leads_nowhere_else() {
    for work in [
        (|f: &Folder| f.hold(Path::new("sub/a.txt")).map(drop)) as fn(&Folder) -> io::Result<()>,
        |f| f.make_folders(Path::new("sub/new")).map(drop),
        |f| f.remove_file(Path::new("sub/a.txt")),
        |f| {
            let found = f.walk(Path::new(""), |_| true).count();
            // The folder and what had been listed in it.
            assert_eq!(found, 2);
            Ok(())
        },
    ] {
        let (_base, root, outside) = places();
        let folder = Folder::open(&root).unwrap();
        let (sub, away) = (root.join("sub"), outside.clone());
        let _changing = before_opening(move |path| {
            if path.starts_with(&sub) && !sub.is_symlink() {
                fs::rename(&sub, sub.with_extension("moved")).unwrap();
                std::os::unix::fs::symlink(&away, &sub).unwrap();
            }
        });
        if let Err(e) = work(&folder) {
            assert!(is_link(&e), "{e}");
        }
        assert!(root.join("sub").is_symlink(), "the folder was replaced");
        let left: Vec<_> = fs::read_dir(&outside).unwrap().collect();
        assert_eq!(left.len(), 1, "{left:?}");
        assert_eq!(fs::read_to_string(outside.join("a.txt")).unwrap(), "out");
    }
}
