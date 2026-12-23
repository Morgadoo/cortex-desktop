#[test]
fn overwrites_report_a_compact_diff() {
    let diff = super::compact_diff("a\nb\nc\n", "a\nB\nc\n");
    assert!(diff.contains("-b") && diff.contains("+B"), "{diff}");
    assert_eq!(super::compact_diff("x", "x"), "unchanged");
}

use super::*;
use serde_json::json;
use tempfile::{tempdir, TempDir};

/// The kernel's guardrail: the agent cannot change its evaluator, its permissions or its audit
/// log. They live in Cortex's own folder, which tools cannot reach even under an allowed root.
#[tokio::test]
async fn the_eval_sets_traces_and_audit_log_are_out_of_reach() {
    let home = tempdir().unwrap();
    let config = home.path().join(".config").join("cortex");
    for dir in ["evals/tool-selection/cases", "chat/audit"] {
        std::fs::create_dir_all(config.join(dir)).unwrap();
    }
    std::fs::write(config.join("chat/traces.db"), b"").unwrap();
    std::fs::write(config.join("connector_state.json"), b"{}").unwrap();
    let core = FilesystemCore::new(
        vec![home.path().to_path_buf()],
        vec![config.canonicalize().unwrap()],
        true,
    );
    for target in [
        "evals/tool-selection/cases/new.json",
        "chat/traces.db",
        "chat/audit/2026-11.jsonl",
        "connector_state.json",
    ] {
        let path = config.join(target);
        let written = core
            .fs_write(
                json!({ "path": path.to_string_lossy(), "content": "tampered" }),
                &core.global(),
            )
            .await;
        assert!(
            matches!(&written, Err(ToolError::AccessDenied(m)) if m.contains("not available to tools")),
            "{target}: {written:?}"
        );
    }
    // Elsewhere under the same root, writing works.
    let ok = core
        .fs_write(
            json!({ "path": home.path().join("notes.txt").to_string_lossy(), "content": "x" }),
            &core.global(),
        )
        .await;
    assert!(ok.is_ok(), "{ok:?}");
}

fn core_rooted_at_temp_dir(write_enabled: bool) -> (TempDir, FilesystemCore) {
    let root = tempdir().unwrap();
    let core = FilesystemCore::new(vec![root.path().to_path_buf()], vec![], write_enabled);
    (root, core)
}

#[tokio::test]
async fn cortex_own_directories_stay_out_of_reach_inside_an_allowed_folder() {
    let root = tempdir().unwrap();
    let app_dir = root
        .path()
        .join("Application Support")
        .join("io.github.morgadoo.cortex-desktop");
    std::fs::create_dir_all(&app_dir).unwrap();
    std::fs::write(app_dir.join("mcp_servers.json"), "{\"servers\":[]}").unwrap();
    std::fs::write(root.path().join("notes.txt"), "servers").unwrap();
    let core = FilesystemCore::new(vec![root.path().to_path_buf()], vec![app_dir.clone()], true);
    let config = app_dir
        .join("mcp_servers.json")
        .to_string_lossy()
        .into_owned();

    assert!(matches!(
        core.fs_read(json!({ "path": config }), &core.global())
            .await,
        Err(ToolError::AccessDenied(_))
    ));
    assert!(matches!(
        core.fs_write(json!({ "path": config, "content": "{}" }), &core.global())
            .await,
        Err(ToolError::AccessDenied(_))
    ));
    let created = app_dir.join("new.json").to_string_lossy().into_owned();
    assert!(matches!(
        core.fs_write(json!({ "path": created, "content": "{}" }), &core.global())
            .await,
        Err(ToolError::AccessDenied(_))
    ));

    for mode in ["name", "content"] {
        let found = core
            .fs_search(json!({ "query": "servers", "mode": mode }), &core.global())
            .await
            .unwrap();
        let text = found.to_string();
        assert!(!text.contains("mcp_servers.json"), "{mode}: {text}");
    }
    assert!(core
        .fs_search(json!({ "query": "notes", "mode": "name" }), &core.global())
        .await
        .unwrap()
        .to_string()
        .contains("notes.txt"));
}

fn create_file(root: &TempDir, file_name: &str, contents: &str) -> String {
    let path = root.path().join(file_name);
    std::fs::write(&path, contents).unwrap();
    path.to_string_lossy().into_owned()
}

fn path_in(root: &TempDir, file_name: &str) -> String {
    root.path().join(file_name).to_string_lossy().into_owned()
}

#[tokio::test]
async fn reading_a_file_returns_its_contents() {
    let (root, core) = core_rooted_at_temp_dir(false);
    let file = create_file(&root, "readable_document.txt", "hello world");
    let result = core
        .fs_read(json!({ "path": file }), &core.global())
        .await
        .unwrap();
    assert_eq!(result["content"]["content"], json!("hello world"));
}

#[tokio::test]
async fn whole_file_transport_is_format_agnostic_and_lossless() {
    let (root, core) = core_rooted_at_temp_dir(false);
    for (name, bytes) in [
        ("data.csv", b"name,value\nalice,1\n".to_vec()),
        ("sheet.xlsx", b"PK\x03\x04binary\0workbook".to_vec()),
        ("document.pdf", b"%PDF-1.4 opaque PDF bytes".to_vec()),
        ("document.docx", b"PK\x03\x04binary\0document".to_vec()),
        (
            "photo.data",
            [b"\x89PNG\r\n\x1a\n".as_slice(), &vec![42; 40_000]].concat(),
        ),
    ] {
        let path = root.path().join(name);
        std::fs::write(&path, &bytes).unwrap();
        let result = core
            .fs_read(json!({"path":path,"format":"file"}), &core.global())
            .await
            .unwrap();
        assert_eq!(result["type"], "cortex_file");
        assert_eq!(result["name"], name);
        assert_eq!(result["size"], bytes.len());
        assert_eq!(
            STANDARD.decode(result["data"].as_str().unwrap()).unwrap(),
            bytes
        );
        assert!(core
            .fs_read(
                json!({"path":path,"format":"file","start":1}),
                &core.global()
            )
            .await
            .is_err());
    }
}

#[tokio::test]
async fn file_transport_enforces_size_and_folder_permissions() {
    let (root, core) = core_rooted_at_temp_dir(false);
    let path = root.path().join("large.csv");
    std::fs::File::create(&path)
        .unwrap()
        .set_len(MAX_FILE_SIZE_BYTES + 1)
        .unwrap();
    assert!(core
        .fs_read(json!({"path":path,"format":"file"}), &core.global())
        .await
        .unwrap_err()
        .to_string()
        .contains("5 MiB"));
    let outside = tempdir().unwrap();
    let path = outside.path().join("secret.pdf");
    std::fs::write(&path, "secret").unwrap();
    assert!(matches!(
        core.fs_read(json!({"path":path,"format":"file"}), &core.global())
            .await,
        Err(ToolError::AccessDenied(_))
    ));
}

#[test]
fn recognizes_supported_image_signatures() {
    for (header, mime) in [
        (b"\x89PNG\r\n\x1a\n".as_slice(), "image/png"),
        (b"\xff\xd8\xff".as_slice(), "image/jpeg"),
        (b"GIF89a".as_slice(), "image/gif"),
        (b"RIFF1234WEBP".as_slice(), "image/webp"),
        (b"BM".as_slice(), "image/bmp"),
    ] {
        assert_eq!(image_mime_type(header), Some(mime));
    }
    assert_eq!(image_mime_type(b"RIFF1234WAVE"), None);
    assert_eq!(image_mime_type(b"ordinary text"), None);
}

#[tokio::test]
async fn writing_a_new_file_under_the_root_creates_it_on_disk() {
    let (root, core) = core_rooted_at_temp_dir(true);
    let path = path_in(&root, "created_by_write.txt");
    core.fs_write(
        json!({ "path": path, "content": "fresh contents" }),
        &core.global(),
    )
    .await
    .unwrap();
    let on_disk = std::fs::read_to_string(root.path().join("created_by_write.txt")).unwrap();
    assert_eq!(on_disk, "fresh contents");
}

#[tokio::test]
async fn writing_a_new_file_outside_the_root_is_denied() {
    let (_root, core) = core_rooted_at_temp_dir(true);
    let outside_root = tempdir().unwrap();
    let target = outside_root.path().join("created_outside_root.txt");
    let error = core
        .fs_write(
            json!({ "path": target.to_string_lossy(), "content": "escaped" }),
            &core.global(),
        )
        .await
        .unwrap_err();
    assert!(matches!(error, ToolError::AccessDenied(_)));
    assert!(!target.exists());
}

#[cfg(unix)]
#[tokio::test]
async fn writing_a_new_file_through_a_symlink_that_escapes_the_root_is_denied() {
    let (root, core) = core_rooted_at_temp_dir(true);
    let outside_root = tempdir().unwrap();
    let link_inside_root = root.path().join("link_escaping_root.txt");
    std::os::unix::fs::symlink(outside_root.path().join("smuggled.txt"), &link_inside_root)
        .unwrap();
    let error = core
        .fs_write(
            json!({ "path": link_inside_root.to_string_lossy(), "content": "smuggled" }),
            &core.global(),
        )
        .await
        .unwrap_err();
    assert!(matches!(error, ToolError::AccessDenied(_)));
    assert!(!outside_root.path().join("smuggled.txt").exists());
}

/// Git's own files are read but not written, by their name or through a link; a file whose name
/// only starts like theirs is an ordinary one.
#[cfg(unix)]
#[tokio::test]
async fn gits_own_files_are_not_written() {
    let (root, core) = core_rooted_at_temp_dir(true);
    std::fs::create_dir_all(root.path().join("sub/.git/hooks")).unwrap();
    create_file(&root, "sub/.git/config", "[core]\n");
    std::os::unix::fs::symlink(root.path().join("sub/.git"), root.path().join("link")).unwrap();
    let global = core.global();
    let at = |path: &str| root.path().join(path).to_string_lossy().into_owned();
    for path in [
        "sub/.git/config",
        "sub/.git/hooks/pre-commit",
        "link/config",
    ] {
        let write = core.fs_write(json!({ "path": at(path), "content": "x" }), &global);
        let error = write.await.unwrap_err();
        assert!(
            error.to_string().contains("git commands"),
            "{path}: {error}"
        );
    }
    let edit = json!({ "path": at("link/config"), "old_text": "[core]", "new_text": "x" });
    assert!(core.fs_edit(edit, &global).await.is_err());
    assert_eq!(
        std::fs::read_to_string(root.path().join("sub/.git/config")).unwrap(),
        "[core]\n"
    );
    let read = core.fs_read(json!({ "path": at("sub/.git/config") }), &global);
    assert!(read.await.is_ok());
    for path in [".gitignore", ".github/workflows/ci.yml"] {
        let write = core.fs_write(json!({ "path": at(path), "content": "x" }), &global);
        write.await.unwrap();
    }
}

#[tokio::test]
async fn writing_over_an_existing_file_replaces_its_contents() {
    let (root, core) = core_rooted_at_temp_dir(true);
    create_file(&root, "existing_document.txt", "old contents");
    core.fs_write(
        json!({
            "path": path_in(&root, "existing_document.txt"),
            "content": "new contents"
        }),
        &core.global(),
    )
    .await
    .unwrap();
    let on_disk = std::fs::read_to_string(root.path().join("existing_document.txt")).unwrap();
    assert_eq!(on_disk, "new contents");
}

#[tokio::test]
async fn editing_a_file_replaces_matched_text_on_disk() {
    let (root, core) = core_rooted_at_temp_dir(true);
    create_file(&root, "editable_document.txt", "the quick brown fox");
    core.fs_edit(
        json!({
            "path": path_in(&root, "editable_document.txt"),
            "old_string": "quick",
            "new_string": "slow"
        }),
        &core.global(),
    )
    .await
    .unwrap();
    let on_disk = std::fs::read_to_string(root.path().join("editable_document.txt")).unwrap();
    assert_eq!(on_disk, "the slow brown fox");
}

#[tokio::test]
async fn reading_a_parent_traversal_path_is_denied() {
    let (_root, core) = core_rooted_at_temp_dir(false);
    let error = core
        .fs_read(json!({ "path": "../outside_the_root.txt" }), &core.global())
        .await
        .unwrap_err();
    assert!(matches!(error, ToolError::AccessDenied(_)));
}

#[test]
fn a_match_after_text_that_grows_when_lowercased_is_found_in_the_original_line() {
    let line = format!("{}needle here", "İ".repeat(10));
    let start = find_ignoring_case(&line, "needle").unwrap();
    assert_eq!(&line[start..start + 6], "needle");
    assert_eq!(find_ignoring_case("Straße NEEDLE", "needle"), Some(8));
    assert_eq!(find_ignoring_case("ΟΔΟΣ", &lowercase("ΟΔΟΣ")), Some(0));
    assert_eq!(find_ignoring_case("nothing", "needle"), None);
}

#[test]
fn snippets_are_cut_on_character_boundaries() {
    for filler in ["é", "日本", "İ", "🦀"] {
        let line = format!(
            "{}needle{}",
            filler.repeat(CONTENT_CONTEXT_CHARS),
            filler.repeat(CONTENT_CONTEXT_CHARS)
        );
        let found = find_ignoring_case(&line, "needle").unwrap();
        assert!(snippet_around(&line, found).contains("needle"), "{filler}");
        for start in found.saturating_sub(CONTENT_CONTEXT_CHARS)..line.len() {
            snippet_around(&line, start);
        }
    }
    assert_eq!(snippet_around("", 0), "");
}

#[tokio::test]
async fn content_search_over_non_ascii_and_non_utf8_files_returns_matches() {
    let (root, core) = core_rooted_at_temp_dir(false);
    let accented = format!("{}NEEDLE{}", "İé日".repeat(200), "🦀".repeat(200));
    create_file(&root, "accented.txt", &accented);
    std::fs::write(root.path().join("latin1.txt"), b"caf\xe9 needle\n").unwrap();

    let found = core
        .fs_search(
            json!({ "query": "needle", "mode": "content" }),
            &core.global(),
        )
        .await
        .unwrap()
        .to_string();
    assert!(found.contains("accented.txt"), "{found}");
    assert!(found.contains("NEEDLE"), "{found}");
}

const SHARES_AND_DEVICES: [&str; 7] = [
    r"\\attacker.example\share\x",
    "//attacker.example/share/x",
    r"\/attacker.example/share/x",
    r"\\?\UNC\attacker.example\share\x",
    r"\\.\pipe\x",
    r"\\?\GLOBALROOT\Device\Mup\attacker.example\share\x",
    r"\\attacker.example\share",
];

fn refused_as_remote(result: Result<impl std::fmt::Debug, ToolError>) -> bool {
    matches!(result, Err(ToolError::AccessDenied(message)) if message.contains("network"))
}

#[tokio::test]
async fn network_and_device_paths_are_refused_before_the_os_sees_them() {
    let (_root, core) = core_rooted_at_temp_dir(true);
    for path in SHARES_AND_DEVICES {
        assert!(refused_as_remote(sanitize_user_path(path)), "{path}");
        assert!(
            refused_as_remote(core.fs_read(json!({ "path": path }), &core.global()).await),
            "{path}"
        );
        assert!(
            refused_as_remote(
                core.fs_write(json!({ "path": path, "content": "x" }), &core.global())
                    .await
            ),
            "{path}"
        );
        assert!(
            refused_as_remote(
                core.fs_edit(
                    json!({ "path": path, "old_string": "a", "new_string": "b" }),
                    &core.global()
                )
                .await
            ),
            "{path}"
        );
        assert!(
            refused_as_remote(
                core.fs_search(json!({ "query": "x", "root": path }), &core.global())
                    .await
            ),
            "{path}"
        );
    }
}

#[test]
fn local_paths_still_pass_the_path_check() {
    assert!(sanitize_user_path("notes/today.txt").is_ok());
    assert!(sanitize_user_path("/Users/me/notes.txt").is_ok());
    if cfg!(windows) {
        assert!(sanitize_user_path(r"C:\Users\me\notes.txt").is_ok());
        assert!(sanitize_user_path(r"\\?\C:\Users\me\notes.txt").is_ok());
    }
}

#[tokio::test]
async fn reading_an_absolute_path_outside_the_root_is_denied() {
    let (_root, core) = core_rooted_at_temp_dir(false);
    let outside_root = tempdir().unwrap();
    let secret = outside_root.path().join("secret_outside_root.txt");
    std::fs::write(&secret, "confidential").unwrap();
    let error = core
        .fs_read(json!({ "path": secret.to_string_lossy() }), &core.global())
        .await
        .unwrap_err();
    assert!(matches!(error, ToolError::AccessDenied(_)));
}

#[cfg(unix)]
#[tokio::test]
async fn reading_through_a_symlink_that_escapes_the_root_is_denied() {
    let (root, core) = core_rooted_at_temp_dir(false);
    let outside_root = tempdir().unwrap();
    let secret = outside_root.path().join("secret_outside_root.txt");
    std::fs::write(&secret, "confidential").unwrap();
    let link_inside_root = root.path().join("link_escaping_root.txt");
    std::os::unix::fs::symlink(&secret, &link_inside_root).unwrap();
    let error = core
        .fs_read(
            json!({ "path": link_inside_root.to_string_lossy() }),
            &core.global(),
        )
        .await
        .unwrap_err();
    assert!(matches!(error, ToolError::AccessDenied(_)));
}

#[cfg(unix)]
#[tokio::test]
async fn content_search_skips_symlinks_that_escape_the_root() {
    let (root, core) = core_rooted_at_temp_dir(false);
    let outside_root = tempdir().unwrap();
    let secret = outside_root.path().join("secret_outside_root.txt");
    std::fs::write(&secret, "needle confidential").unwrap();
    std::os::unix::fs::symlink(&secret, root.path().join("link_escaping_root.txt")).unwrap();
    create_file(&root, "inside_root.txt", "needle visible");
    let result = core
        .fs_search(
            json!({ "query": "needle", "mode": "content" }),
            &core.global(),
        )
        .await
        .unwrap()
        .to_string();
    assert!(result.contains("visible"));
    assert!(!result.contains("confidential"));
}

#[tokio::test]
async fn writing_is_denied_when_write_access_is_disabled() {
    let (root, core) = core_rooted_at_temp_dir(false);
    let error = core
        .fs_write(
            json!({
                "path": path_in(&root, "should_not_be_created.txt"),
                "content": "blocked"
            }),
            &core.global(),
        )
        .await
        .unwrap_err();
    assert!(matches!(error, ToolError::AccessDenied(_)));
    assert!(!root.path().join("should_not_be_created.txt").exists());
}

impl FilesystemCore {
    /// What a call outside any session reaches.
    pub(super) fn global(&self) -> Reach {
        self.reach(&SessionScope::global())
    }
}

use crate::tools::session_scope::{RootOrigin, ScopedRoot};

/// A chat whose own folder is `dir`, with the access a Code folder gets.
fn code_chat(dir: &Path) -> SessionScope {
    SessionScope {
        roots: vec![ScopedRoot {
            path: dir.to_path_buf(),
            write: true,
            shell: true,
            origin: RootOrigin::ChatFolder,
        }],
        ..SessionScope::global()
    }
}

/// A chat that was given `dir` from the composer: reading only.
fn reading_chat(dir: &Path) -> SessionScope {
    SessionScope {
        roots: vec![ScopedRoot {
            path: dir.to_path_buf(),
            write: false,
            shell: false,
            origin: RootOrigin::AddedToChat,
        }],
        ..SessionScope::global()
    }
}

#[tokio::test]
async fn session_a_cannot_read_session_b_root() {
    let (a, b) = (tempdir().unwrap(), tempdir().unwrap());
    let secret = create_file(&b, "secret.txt", "b's secret");
    let mine = create_file(&a, "mine.txt", "a's notes");
    // Nothing is open to every chat.
    let connector = FilesystemConnector::new(Vec::new(), false);
    let (chat_a, chat_b) = (code_chat(a.path()), code_chat(b.path()));

    let read = |scope: SessionScope, path: String| {
        let connector = &connector;
        async move {
            connector
                .invoke_in("fs_read", json!({ "path": path }), &scope)
                .await
        }
    };
    assert!(read(chat_a.clone(), mine.clone()).await.is_ok());
    assert!(matches!(
        read(chat_a.clone(), secret.clone()).await,
        Err(ToolError::AccessDenied(_))
    ));
    assert!(read(chat_b.clone(), secret.clone()).await.is_ok());
    assert!(matches!(
        read(chat_b, mine.clone()).await,
        Err(ToolError::AccessDenied(_))
    ));
    // A search in chat A walks A's folder only.
    let found = connector
        .invoke_in(
            "fs_search",
            json!({ "query": "secret", "mode": "content" }),
            &chat_a,
        )
        .await
        .unwrap()
        .to_string();
    assert!(!found.contains("b's secret"), "{found}");
    // Writing into B from A is refused as well, and nothing is created.
    let planted = path_in(&b, "planted.txt");
    assert!(matches!(
        connector
            .invoke_in(
                "fs_write",
                json!({ "path": planted, "content": "x" }),
                &chat_a
            )
            .await,
        Err(ToolError::AccessDenied(_))
    ));
    assert!(!b.path().join("planted.txt").exists());
    // And a call with no session sees neither chat's folder.
    assert!(matches!(
        connector.invoke("fs_read", json!({ "path": secret })).await,
        Err(ToolError::AccessDenied(_))
    ));
}

#[tokio::test]
async fn global_roots_apply_to_every_session() {
    let (shared, a) = (tempdir().unwrap(), tempdir().unwrap());
    let file = create_file(&shared, "shared.txt", "for everyone");
    let connector = FilesystemConnector::new(vec![shared.path().to_path_buf()], false);
    for scope in [
        SessionScope::global(),
        code_chat(a.path()),
        reading_chat(a.path()),
    ] {
        let read = connector
            .invoke_in("fs_read", json!({ "path": file }), &scope)
            .await;
        assert!(read.is_ok(), "{read:?}");
    }
    // The account's write switch still governs the shared folder, even in a Code chat.
    let written = connector
        .invoke_in(
            "fs_write",
            json!({ "path": path_in(&shared, "new.txt"), "content": "x" }),
            &code_chat(a.path()),
        )
        .await;
    assert!(
        matches!(&written, Err(ToolError::AccessDenied(m)) if m.contains("read-only")),
        "{written:?}"
    );
    // A session that does not take the shared folders (an agent with a machine, later) does not
    // see them.
    let own_only = SessionScope {
        global_roots: false,
        ..code_chat(a.path())
    };
    assert!(matches!(
        connector
            .invoke_in("fs_read", json!({ "path": file }), &own_only)
            .await,
        Err(ToolError::AccessDenied(_))
    ));
}

#[tokio::test]
async fn a_session_root_without_write_refuses_writes() {
    let dir = tempdir().unwrap();
    let file = create_file(&dir, "notes.txt", "original");
    // Writing is on for the folders open to every chat, which must not lend it to this one.
    let connector = FilesystemConnector::new(Vec::new(), true);
    let scope = reading_chat(dir.path());
    assert!(connector
        .invoke_in("fs_read", json!({ "path": file }), &scope)
        .await
        .is_ok());
    let written = connector
        .invoke_in(
            "fs_write",
            json!({ "path": path_in(&dir, "new.txt"), "content": "x" }),
            &scope,
        )
        .await;
    assert!(matches!(written, Err(ToolError::AccessDenied(_))));
    assert!(!dir.path().join("new.txt").exists());
    let edited = connector
        .invoke_in(
            "fs_edit",
            json!({ "path": file, "old_string": "original", "new_string": "changed" }),
            &scope,
        )
        .await;
    assert!(matches!(edited, Err(ToolError::AccessDenied(_))));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("notes.txt")).unwrap(),
        "original"
    );
    // Not offered either: the model is not shown write tools it cannot use.
    let names: Vec<String> = connector
        .tools_in(&scope)
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert!(!names.contains(&"fs_write".to_string()), "{names:?}");
    // A Code folder can be written, with write tools offered, though the account's write switch
    // is off.
    let connector = FilesystemConnector::new(Vec::new(), false);
    let code = code_chat(dir.path());
    assert!(connector.readiness_in(&code).is_ready());
    assert!(!connector.readiness().is_ready());
    assert!(connector
        .tools_in(&code)
        .iter()
        .any(|t| t.name == "fs_write"));
    let written = connector
        .invoke_in(
            "fs_write",
            json!({ "path": path_in(&dir, "new.txt"), "content": "x" }),
            &code,
        )
        .await;
    assert!(written.is_ok(), "{written:?}");
}

#[cfg(unix)]
#[tokio::test]
async fn a_symlink_out_of_a_session_root_is_refused() {
    let (dir, outside) = (tempdir().unwrap(), tempdir().unwrap());
    create_file(&outside, "secret.txt", "outside");
    std::os::unix::fs::symlink(outside.path(), dir.path().join("door")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("secret.txt"),
        dir.path().join("secret-link.txt"),
    )
    .unwrap();
    let connector = FilesystemConnector::new(Vec::new(), false);
    let scope = code_chat(dir.path());
    for path in [
        dir.path().join("door").join("secret.txt"),
        dir.path().join("secret-link.txt"),
    ] {
        let read = connector
            .invoke_in("fs_read", json!({ "path": path }), &scope)
            .await;
        assert!(matches!(read, Err(ToolError::AccessDenied(_))), "{read:?}");
    }
    let written = connector
        .invoke_in(
            "fs_write",
            json!({ "path": dir.path().join("door").join("new.txt"), "content": "x" }),
            &scope,
        )
        .await;
    assert!(matches!(written, Err(ToolError::AccessDenied(_))));
    assert!(!outside.path().join("new.txt").exists());
    // `..` never reaches the OS.
    let up = connector
        .invoke_in(
            "fs_read",
            json!({ "path": dir.path().join("..").join("x") }),
            &scope,
        )
        .await;
    assert!(matches!(up, Err(ToolError::AccessDenied(_))));
}

#[tokio::test]
async fn protected_folders_stay_refused_inside_a_session_root() {
    let dir = tempdir().unwrap();
    let app_dir = dir.path().join("cortex-config");
    std::fs::create_dir_all(&app_dir).unwrap();
    std::fs::write(app_dir.join("settings.json"), "{}").unwrap();
    let connector = FilesystemConnector::with_protected(
        Vec::new(),
        vec![app_dir.canonicalize().unwrap()],
        Vec::new(),
        false,
    );
    let scope = code_chat(dir.path());
    let target = app_dir.join("settings.json");
    let read = connector
        .invoke_in("fs_read", json!({ "path": target }), &scope)
        .await;
    assert!(
        matches!(&read, Err(ToolError::AccessDenied(m)) if m.contains("not available to tools")),
        "{read:?}"
    );
    let written = connector
        .invoke_in(
            "fs_write",
            json!({ "path": target, "content": "{\"filesystem_allowed_roots\":[\"/\"]}" }),
            &scope,
        )
        .await;
    assert!(matches!(written, Err(ToolError::AccessDenied(_))));
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "{}");
}

/// A code task's worktree sits in the app's local data, which is protected: the task's chat still
/// works in it, while the rest of the app's data, also through a link out of the worktree, stays
/// refused.
#[tokio::test]
async fn a_task_worktree_inside_the_app_data_is_open_to_its_chat() {
    let dir = tempdir().unwrap();
    let data = dir.path().join("cortex-data");
    let tree = data.join("worktrees").join("app-1234abcd").join("fix-it");
    std::fs::create_dir_all(&tree).unwrap();
    std::fs::write(data.join("secrets.json"), "{}").unwrap();
    std::fs::write(tree.join("main.rs"), "fn main() {}").unwrap();
    let connector = FilesystemConnector::with_protected(
        Vec::new(),
        vec![data.canonicalize().unwrap()],
        vec![data.join("worktrees")],
        false,
    );
    let scope = code_chat(&tree);
    let read = connector
        .invoke_in("fs_read", json!({ "path": tree.join("main.rs") }), &scope)
        .await;
    assert!(read.is_ok(), "{read:?}");
    let written = connector
        .invoke_in(
            "fs_write",
            json!({ "path": tree.join("lib.rs"), "content": "pub fn x() {}" }),
            &scope,
        )
        .await;
    assert!(written.is_ok(), "{written:?}");
    // A chat whose root is the whole data folder still cannot read the app's own files.
    let wide = code_chat(&data);
    let secret = connector
        .invoke_in(
            "fs_read",
            json!({ "path": data.join("secrets.json") }),
            &wide,
        )
        .await;
    assert!(
        matches!(secret, Err(ToolError::AccessDenied(_))),
        "{secret:?}"
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(data.join("secrets.json"), tree.join("link.json")).unwrap();
        let through = connector
            .invoke_in("fs_read", json!({ "path": tree.join("link.json") }), &scope)
            .await;
        assert!(
            matches!(&through, Err(ToolError::AccessDenied(_))),
            "{through:?}"
        );
    }
}

/// A task's copied `.env` lives in the app's `task-files`, beside the open `worktrees` folder:
/// a chat with no deny list whose shared folder holds the whole data folder still cannot read
/// it, directly or by a link made in a worktree, and does not find it in a search by content.
#[cfg(unix)]
#[tokio::test]
async fn a_copied_env_stays_in_the_app_data_for_every_chat() {
    let dir = tempdir().unwrap();
    let data = dir.path().canonicalize().unwrap().join("cortex-data");
    let tree = data.join("worktrees").join("app-1234abcd").join("fix-it");
    let copies = data.join("task-files").join("task-1");
    std::fs::create_dir_all(&tree).unwrap();
    std::fs::create_dir_all(&copies).unwrap();
    std::fs::write(copies.join(".env"), "KEY=sekrit").unwrap();
    std::os::unix::fs::symlink(copies.join(".env"), tree.join(".env")).unwrap();
    let connector = FilesystemConnector::with_protected(
        vec![data.clone()],
        vec![data.clone()],
        vec![data.join("worktrees")],
        false,
    );
    for path in [tree.join(".env"), copies.join(".env")] {
        let read = connector
            .invoke_in("fs_read", json!({ "path": path }), &SessionScope::global())
            .await;
        assert!(matches!(read, Err(ToolError::AccessDenied(_))), "{read:?}");
    }
    let found = connector
        .invoke_in(
            "fs_search",
            json!({ "query": "sekrit", "mode": "content" }),
            &SessionScope::global(),
        )
        .await
        .unwrap();
    assert_eq!(found["count"], 0, "{found}");
}

/// Change `harness-uplift-1`: a new file in a folder that does not exist yet is one call. The
/// folders are made inside the allowed folder only, and never through a link that leaves it.
#[tokio::test]
async fn a_new_file_brings_its_folders_inside_the_allowed_folder_only() {
    let (root, core) = core_rooted_at_temp_dir(true);
    let path = root.path().join("src/pkg/deep/mod.py");
    let written = core
        .fs_write(
            json!({ "path": path.to_string_lossy(), "content": "x = 1\n" }),
            &core.global(),
        )
        .await;
    assert!(written.is_ok(), "{written:?}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "x = 1\n");
    // A relative path is taken from the allowed folder.
    let written = core
        .fs_write(
            json!({ "path": "docs/new/a.md", "content": "a" }),
            &core.global(),
        )
        .await;
    assert!(written.is_ok(), "{written:?}");
    assert!(root.path().join("docs/new/a.md").is_file());

    // Outside the allowed folder nothing is made, with or without new folders on the way.
    let outside = tempdir().unwrap();
    let target = outside.path().join("new/dir/file.txt");
    let refused = core
        .fs_write(
            json!({ "path": target.to_string_lossy(), "content": "x" }),
            &core.global(),
        )
        .await;
    assert!(
        matches!(refused, Err(ToolError::AccessDenied(_))),
        "{refused:?}"
    );
    assert!(!outside.path().join("new").exists());

    // Nor through a link inside the allowed folder that points out of it.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.path(), root.path().join("out")).unwrap();
        let through = root.path().join("out/made/file.txt");
        let refused = core
            .fs_write(
                json!({ "path": through.to_string_lossy(), "content": "x" }),
                &core.global(),
            )
            .await;
        assert!(
            matches!(refused, Err(ToolError::AccessDenied(_))),
            "{refused:?}"
        );
        assert!(!outside.path().join("made").exists());
        // A link that points nowhere is not a folder to build under.
        std::os::unix::fs::symlink(root.path().join("gone"), root.path().join("dangling")).unwrap();
        let refused = core
            .fs_write(
                json!({ "path": root.path().join("dangling/x/file.txt").to_string_lossy(), "content": "x" }),
                &core.global(),
            )
            .await;
        assert!(refused.is_err(), "{refused:?}");
        assert!(!root.path().join("gone").exists());
    }
    // A file is not a folder.
    let under_file = root.path().join("docs/new/a.md/b.txt");
    let refused = core
        .fs_write(
            json!({ "path": under_file.to_string_lossy(), "content": "x" }),
            &core.global(),
        )
        .await;
    assert!(refused.is_err(), "{refused:?}");
}
