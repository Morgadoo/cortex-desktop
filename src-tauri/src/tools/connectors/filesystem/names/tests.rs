use super::*;
use crate::tools::allowed_folder::AllowedFolder;
use crate::tools::session_scope::{RootOrigin, ScopedRoot};
use std::fs;
use tempfile::{tempdir, TempDir};

/// A folder with `files`, each made with the folders it is in; one that ends in `/` is a folder.
fn folder(files: &[&str]) -> TempDir {
    let dir = tempdir().unwrap();
    add(dir.path(), files);
    dir
}

fn add(dir: &Path, files: &[&str]) {
    for file in files {
        let path = dir.join(file);
        if file.ends_with('/') {
            fs::create_dir_all(path).unwrap();
        } else {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "text").unwrap();
        }
    }
}

fn root(dir: &Path, origin: RootOrigin) -> ScopedRoot {
    ScopedRoot {
        folder: dir.into(),
        write: false,
        shell: false,
        origin,
    }
}

fn chat(dirs: &[&TempDir]) -> SessionScope {
    let added = |dir: &&TempDir| root(dir.path(), RootOrigin::AddedToChat);
    SessionScope {
        roots: dirs.iter().map(added).collect(),
        ..SessionScope::global()
    }
}

fn names(scope: &SessionScope) -> Vec<FolderNames> {
    FilesystemCore::new(vec![], vec![], false).folder_names(scope)
}

fn numbered(prefix: &str, many: usize) -> Vec<String> {
    (0..many).map(|n| format!("{prefix}{n:04}.txt")).collect()
}

fn refs(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

#[test]
fn the_top_comes_first_and_then_one_level_down() {
    let dir = folder(&[
        "contas/luz.pdf",
        "contas/2025/agua.pdf",
        "Bolo.txt",
        "avó.txt",
    ]);
    let found = names(&chat(&[&dir]));
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].names,
        [
            "avó.txt",
            "Bolo.txt",
            "contas/",
            "contas/2025/",
            "contas/luz.pdf"
        ]
    );
    assert_eq!((found[0].left_out, found[0].more), (0, true));
    assert_eq!(found[0].origin, RootOrigin::AddedToChat);
}

#[test]
fn a_small_folder_is_there_whole_and_an_empty_one_has_no_names() {
    let (small, empty) = (folder(&["a.txt", "b/c.txt"]), folder(&[]));
    let found = names(&chat(&[&small, &empty]));
    assert_eq!(found[0].names, ["a.txt", "b/", "b/c.txt"]);
    assert!(!found[0].more);
    assert_eq!(
        (found[1].names.len(), found[1].left_out, found[1].more),
        (0, 0, false)
    );
}

#[test]
fn a_large_folder_keeps_to_the_limit_and_says_what_is_left_out() {
    let dir = folder(&refs(&numbered("n", 75)));
    let found = names(&chat(&[&dir]));
    assert_eq!((found[0].names.len(), found[0].left_out), (MOST_NAMES, 15));

    // The top is there whole; what is one level down does not fit, so none of it is.
    let below: Vec<_> = numbered("inside/m", 900);
    let dir = folder(&[refs(&numbered("n", 44)), refs(&below)].concat());
    let found = names(&chat(&[&dir]));
    assert_eq!((found[0].names.len(), found[0].left_out), (45, 0));
    assert!(found[0].more);

    let long: Vec<String> = (0..50)
        .map(|n| format!("{n:02}{}", "x".repeat(180)))
        .collect();
    let found = names(&chat(&[&folder(&refs(&long))]));
    assert!(found[0].names.iter().map(String::len).sum::<usize>() <= MOST_CHARS);
    assert_eq!(found[0].names.len() + found[0].left_out, 50);
}

#[test]
fn a_folder_too_large_to_read_says_that_there_is_more() {
    let dir = folder(&refs(&numbered("n", MOST_READ + 5)));
    let found = names(&chat(&[&dir]));
    assert_eq!(found[0].names.len(), MOST_NAMES);
    assert!(found[0].more);
}

#[test]
fn several_folders_share_the_room() {
    let (large, small) = (folder(&refs(&numbered("n", 75))), folder(&["one.txt"]));
    let found = names(&chat(&[&large, &small]));
    assert_eq!((found[0].names.len(), found[0].left_out), (30, 45));
    assert_eq!(found[1].names, ["one.txt"]);
    // What the small one leaves goes to the next.
    let found = names(&chat(&[&small, &large]));
    assert_eq!(found[1].names.len(), 59);
}

#[test]
fn what_a_search_walks_past_and_hidden_names_are_not_listed() {
    let dir = folder(&[
        ".bashrc",
        ".git/config",
        "node_modules/a.js",
        "target/CACHEDIR.TAG",
        "src/main.rs",
        "src/.secret",
        "cortex/settings.json",
        "keys.env",
    ]);
    let real = dir.path().canonicalize().unwrap();
    let mut scope = chat(&[&dir]);
    scope.hidden = vec![real.join("keys.env")];
    let core = FilesystemCore::new(vec![], vec![real.join("cortex")], false);
    assert_eq!(core.folder_names(&scope)[0].names, ["src/", "src/main.rs"]);
}

/// Only what the chat was given, and nothing of a folder that is gone, refused or a file.
#[test]
fn only_the_chats_own_folders_are_listed() {
    let (own, shared) = (folder(&["own.txt"]), folder(&["shared.txt"]));
    let core = FilesystemCore::new(vec![shared.path().into()], vec![], true);
    let of = |scope: &SessionScope| core.folder_names(scope).len();
    assert_eq!(of(&SessionScope::global()), 0);
    let mut scope = chat(&[&own, &own]);
    assert_eq!(of(&scope), 1, "a folder given twice is listed once");

    let waiting = AllowedFolder {
        waiting: true,
        ..shared.path().into()
    };
    scope.roots[1].folder = waiting;
    scope
        .roots
        .push(root(&own.path().join("own.txt"), RootOrigin::AddedToChat));
    scope
        .roots
        .push(root(&own.path().join("gone"), RootOrigin::TaskFolder));
    let found = core.folder_names(&scope);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].names, ["own.txt"]);
}

/// A link is named and never followed: what it leads to is not in the list.
#[cfg(unix)]
#[test]
fn a_link_is_named_and_not_followed() {
    let (dir, outside) = (folder(&["a.txt"]), folder(&["private.txt"]));
    std::os::unix::fs::symlink(outside.path(), dir.path().join("link")).unwrap();
    assert_eq!(names(&chat(&[&dir]))[0].names, ["a.txt", "link"]);
}

async fn refused(core: &FilesystemCore, scope: &SessionScope, path: &str) -> String {
    let reach = core.reach(scope);
    let read = core.fs_read(json!({ "path": path }), &reach).await;
    read.unwrap_err().to_string()
}

/// The person says the name from memory; the answer has the name the file has.
#[tokio::test]
async fn a_missing_file_is_answered_with_the_names_close_to_it() {
    let dir = folder(&[
        "Orçamento cozinha.txt",
        "orcamento_wc.txt",
        "férias.txt",
        ".orcamento.txt",
        "keys/orcamento.env",
        "sub/README.md",
    ]);
    let core = FilesystemCore::new(vec![], vec![], false);
    let scope = chat(&[&dir]);
    let said = refused(&core, &scope, "orcamento.txt").await;
    assert!(said.contains("there is no file or folder at"), "{said}");
    assert!(!said.contains("denied"), "{said}");
    let names =
        "Close to that name in the same folder: `orcamento_wc.txt`, `Orçamento cozinha.txt`";
    assert!(said.ends_with(names), "{said}");
    assert!(refused(&core, &scope, "ferais.txt")
        .await
        .ends_with("`férias.txt`"));
    assert!(refused(&core, &scope, "sub/readme.txt")
        .await
        .ends_with("`README.md`"));
    // Nothing close, and a folder that is not there either.
    for path in ["plan.md", "gone/orcamento.txt"] {
        let said = refused(&core, &scope, path).await;
        assert!(said.contains("there is no file or folder at"), "{said}");
        assert!(!said.contains("Close to"), "{said}");
    }
}

/// Outside its folders a call learns nothing, not even that a file is missing.
#[tokio::test]
async fn a_folder_the_call_may_not_read_names_nothing() {
    let (dir, outside) = (folder(&["a.txt", "kept.env"]), folder(&["secret plan.txt"]));
    let real = dir.path().canonicalize().unwrap();
    let mut scope = chat(&[&dir]);
    scope.hidden = vec![real.join("kept.env")];
    let core = FilesystemCore::new(vec![], vec![], false);
    let path = outside.path().join("secret plans.txt");
    let said = refused(&core, &scope, path.to_str().unwrap()).await;
    assert!(
        said.contains("denied") && !said.contains("`secret plan.txt`"),
        "{said}"
    );
    assert!(!refused(&core, &scope, "kept.en").await.contains("kept.env"));
}

#[tokio::test]
async fn a_search_by_name_ignores_accents() {
    let dir = folder(&["Orçamento cozinha.txt", "ferias.txt"]);
    let core = FilesystemCore::new(vec![], vec![], false);
    let reach = core.reach(&chat(&[&dir]));
    for (query, name) in [
        ("orcamento", "Orçamento cozinha.txt"),
        ("*COZINHA*", "Orçamento cozinha.txt"),
        ("férias", "ferias.txt"),
    ] {
        let asked = json!({ "query": query, "mode": "name" });
        let found = core.fs_search(asked, &reach).await.unwrap();
        assert_eq!(found["results"][0]["name"], name, "{query}");
    }
}
