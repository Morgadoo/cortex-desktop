use super::*;
use crate::tools::registry::testing::FakeConnector;
use crate::tools::registry::{CallContext, ToolRegistry};
use crate::tools::session_scope::{RootOrigin, ScopedRoot};
use std::fs;
use tempfile::{tempdir, TempDir};

/// A folder with `files`, each made with the folders it is in.
fn folder(files: &[&str]) -> TempDir {
    let dir = tempdir().unwrap();
    for file in files {
        let path = dir.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "text").unwrap();
    }
    dir
}

/// A chat to which the person added `dir`.
fn chat(dir: &TempDir) -> SessionScope {
    let mut scope = SessionScope::global();
    scope.roots.push(ScopedRoot {
        folder: dir.path().into(),
        write: false,
        shell: false,
        origin: RootOrigin::AddedToChat,
    });
    scope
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
    let scope = chat(&dir);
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
    let mut scope = chat(&dir);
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
    let reach = core.reach(&chat(&dir));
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

/// The names in that answer were read in the folder, so they count as any other result of a file
/// tool: once the chat reads a page, it asks before the next address, though the call failed.
#[tokio::test]
async fn the_names_of_a_failed_call_count_as_read() {
    let dir = folder(&["Orçamento cozinha.txt"]);
    let registry = ToolRegistry::new();
    registry.register(FilesystemConnector::new(vec![dir.path().into()], false));
    let browser = FakeConnector::new("browser").listing(&["fetch"]);
    registry.register(browser.read_only());
    let context = || CallContext {
        conversation: Some("chat-1"),
        ..CallContext::default()
    };
    let next = json!({ "url": "https://b.example/2" });
    let asks = || registry.untrusted_reason("browser", "fetch", None, &next, &context());
    let page = cortex_tools::exposure::Scope::of(None, Some("chat-1"));
    registry.record_exposure("browser", "fetch", page, None);
    assert!(asks().is_none(), "a page alone");
    let wanted = json!({ "path": dir.path().join("orcamento.txt") });
    let read = registry
        .dispatch_with_transport(
            "filesystem",
            "fs_read",
            wanted,
            true,
            false,
            false,
            context(),
        )
        .await;
    assert!(read
        .unwrap_err()
        .to_string()
        .contains("`Orçamento cozinha.txt`"));
    assert!(asks().is_some(), "and the names");
}
