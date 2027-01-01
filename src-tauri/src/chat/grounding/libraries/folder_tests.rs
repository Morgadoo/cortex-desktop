//! A mirrored folder covers what is in it, and nothing that a link in it leads to.
#![cfg(unix)]

use super::*;
use crate::support::folder::testing::before_opening;
use std::os::unix::fs::symlink;

struct Here {
    disk: tempfile::TempDir,
    config: tempfile::TempDir,
    library: String,
}

impl Here {
    fn new() -> Self {
        let here = Self {
            disk: tempfile::tempdir().unwrap(),
            config: tempfile::tempdir().unwrap(),
            library: String::new(),
        };
        let library = create(here.config.path(), "Work", "").unwrap().id;
        for folder in ["notes", "elsewhere"] {
            std::fs::create_dir(here.path(folder)).unwrap();
        }
        here.write("elsewhere/private.md", "outside text");
        Self { library, ..here }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.disk.path().canonicalize().unwrap().join(relative)
    }

    fn write(&self, relative: &str, text: &str) {
        std::fs::write(self.path(relative), text).unwrap();
    }

    fn add(&self, folder: &str) -> SyncReport {
        add_folder(self.config.path(), &self.library, &self.path(folder)).unwrap()
    }

    fn sync(&self) -> SyncReport {
        sync(self.config.path(), &self.library).unwrap()
    }

    /// The names of the documents, and the text of all of them.
    fn kept(&self) -> (Vec<String>, String) {
        let library = load(self.config.path(), &self.library).unwrap();
        let text = |d: &Document| document_text(self.config.path(), &library.id, &d.id, 1000);
        let texts: Vec<String> = library.documents.iter().map(|d| text(d).unwrap()).collect();
        let names = library.documents.iter().map(|d| d.name.clone()).collect();
        (names, texts.join("\n"))
    }
}

/// A page in a mirrored folder is read from the file that is held, and within the limits of any
/// page: past them its tags are left out, and its text stays.
#[test]
fn a_page_of_a_mirrored_folder_is_read_within_the_limits_of_a_page() {
    let here = Here::new();
    // Where a table is read as one, text after its rows comes before them.
    let table = "<table><tr><td>first </td></tr>second </table>";
    let page = format!("{}{table}{}", "<div>".repeat(400), "</div>".repeat(400));
    here.write("notes/deep.html", &page);
    let report = here.add("notes");
    assert!(report.errors.is_empty(), "{report:?}");
    let (names, text) = here.kept();
    assert_eq!(names, ["deep.html"]);
    let words: Vec<&str> = text.split_whitespace().collect();
    assert_eq!(words, ["first", "second"]);
}

#[test]
fn links_that_lead_outside_are_left_and_named() {
    let here = Here::new();
    here.write("notes/a.md", "inside text");
    symlink(here.path("elsewhere"), here.path("notes/folder")).unwrap();
    symlink(
        here.path("elsewhere/private.md"),
        here.path("notes/file.md"),
    )
    .unwrap();
    // One that leads inside, one that leads nowhere and a picture elsewhere say nothing.
    symlink("a.md", here.path("notes/same.md")).unwrap();
    symlink("gone.md", here.path("notes/nowhere.md")).unwrap();
    here.write("elsewhere/photo.png", "x");
    symlink(
        here.path("elsewhere/photo.png"),
        here.path("notes/photo.png"),
    )
    .unwrap();
    let report = here.add("notes");
    assert_eq!(here.kept(), (vec!["a.md".into()], "inside text".into()));
    assert_eq!(report.links, ["file.md", "folder"]);
    assert!(report.errors.is_empty(), "{report:?}");
}

#[test]
fn a_document_that_becomes_a_link_leaves_the_library() {
    let here = Here::new();
    here.write("notes/a.md", "inside text");
    here.add("notes");
    std::fs::remove_file(here.path("notes/a.md")).unwrap();
    symlink(here.path("elsewhere/private.md"), here.path("notes/a.md")).unwrap();
    let report = here.sync();
    assert_eq!((report.removed, here.kept().0.len()), (1, 0));
}

#[test]
fn a_folder_with_a_link_in_its_place_is_not_read() {
    let here = Here::new();
    here.write("notes/a.md", "inside text");
    here.add("notes");
    std::fs::rename(here.path("notes"), here.path("kept")).unwrap();
    symlink(here.path("elsewhere"), here.path("notes")).unwrap();
    let report = here.sync();
    assert_eq!(report.replaced, [here.path("notes").to_str().unwrap()]);
    // Kept, for the page to say after a sync that nobody watched.
    let kept = || load(here.config.path(), &here.library).unwrap();
    assert_eq!(kept().not_read, report.replaced);
    assert_eq!(here.kept(), (vec!["a.md".into()], "inside text".into()));
    // Chosen again, it is the folder that the link leads to now.
    here.add("notes");
    assert_eq!(here.kept().0, ["private.md"]);
    assert!(kept().not_read.is_empty());
    assert_eq!(here.sync(), SyncReport::default());
}

#[test]
fn a_folder_chosen_by_a_link_is_the_one_it_led_to() {
    let here = Here::new();
    here.write("notes/a.md", "inside text");
    symlink(here.path("notes"), here.path("shortcut")).unwrap();
    here.add("shortcut");
    std::fs::remove_file(here.path("shortcut")).unwrap();
    symlink(here.path("elsewhere"), here.path("shortcut")).unwrap();
    assert_eq!(here.sync(), SyncReport::default());
    assert_eq!(here.kept(), (vec!["a.md".into()], "inside text".into()));
}

/// The file is replaced by a link after it was found, just before it is opened to be read.
#[test]
fn a_file_replaced_while_it_is_read_is_not_followed() {
    let here = Here::new();
    here.write("notes/a.md", "inside text");
    let (file, outside) = (here.path("notes/a.md"), here.path("elsewhere/private.md"));
    let mut times = 0;
    let _changing = before_opening(move |path| {
        times += usize::from(path == file);
        if times == 2 && !file.is_symlink() {
            std::fs::remove_file(&file).unwrap();
            symlink(&outside, &file).unwrap();
        }
    });
    let report = here.add("notes");
    assert!(here.path("notes/a.md").is_symlink());
    assert_eq!((here.kept().0.len(), report.errors.len()), (0, 1));
}
