use super::*;
use cortex_artifacts::ArtifactType;

#[test]
fn apps_are_served_with_their_own_policy() {
    let dir = tempfile::tempdir().unwrap();
    let app = write_kind(
        dir.path(),
        "c",
        None,
        Some("Timer"),
        "```html\n<!doctype html><html><body><script>1</script></body></html>\n```",
        "assistant",
        Some("app"),
    )
    .unwrap();
    let doc = write(dir.path(), "c", None, None, "# Notes", "assistant").unwrap();
    let ok = serve(dir.path(), &format!("/{}", app.id));
    assert_eq!(ok.status(), 200);
    assert!(String::from_utf8_lossy(ok.body()).starts_with("<!doctype html>"));
    assert!(ok.headers()["Content-Security-Policy"]
        .to_str()
        .unwrap()
        .contains("default-src 'none'"));
    assert_eq!(serve(dir.path(), &format!("/{}", doc.id)).status(), 404);
    assert_eq!(serve(dir.path(), "/../x").status(), 404);
    assert_eq!(list_apps(dir.path()).len(), 1);
    assert!(app_html("<p>hi</p>").contains("<body><p>hi</p></body>"));
}

/// One directive of a policy, without its name.
fn directive<'a>(csp: &'a str, name: &str) -> &'a str {
    csp.split(';')
        .map(str::trim)
        .find_map(|d| d.strip_prefix(name).filter(|rest| rest.starts_with(' ')))
        .unwrap_or_else(|| panic!("no {name} in {csp}"))
        .trim()
}

#[test]
fn the_app_policy_has_no_outbound_network() {
    assert_eq!(directive(APP_CSP, "connect-src"), "'none'");
    assert_eq!(directive(APP_CSP, "frame-src"), "'none'");
    assert_eq!(directive(APP_CSP, "form-action"), "'none'");
    // Images and media only from the app's own files, `data:` and `blob:`.
    for name in ["img-src", "media-src"] {
        for source in directive(APP_CSP, name).split_whitespace() {
            assert!(
                ["cortexapp:", "http://cortexapp.localhost", "data:", "blob:"].contains(&source),
                "{name}: {source}"
            );
        }
    }
    // Published libraries still load.
    assert!(directive(APP_CSP, "script-src").contains("https://cdn.jsdelivr.net"));
    // The same policy is what an app is served with.
    let dir = tempfile::tempdir().unwrap();
    let app = write_kind(
        dir.path(),
        "c",
        None,
        None,
        "<p>x</p>",
        "assistant",
        Some("app"),
    )
    .unwrap();
    let served = serve(dir.path(), &format!("/{}/", app.id));
    assert_eq!(served.headers()["Content-Security-Policy"], APP_CSP);
}

#[test]
fn the_diagram_page_has_its_own_closed_policy() {
    let page = serve(Path::new("/nonexistent"), "/_diagram");
    assert_eq!(page.status(), 200);
    let csp = page.headers()["Content-Security-Policy"].to_str().unwrap();
    assert_eq!(csp, DIAGRAM_CSP);
    assert_eq!(directive(csp, "default-src"), "'none'");
    assert_eq!(directive(csp, "connect-src"), "'none'");
    assert_eq!(
        directive(csp, "script-src"),
        "cortexapp: http://cortexapp.localhost 'unsafe-inline'"
    );
    assert!(!csp.contains("https:") && !csp.contains("https://"));
}

#[test]
fn the_diagram_page_loads_libraries_from_the_app() {
    assert!(!DIAGRAM_HTML.contains("https://"));
    assert!(!DIAGRAM_HTML.contains("http://"));
    for name in LIBRARIES {
        assert!(DIAGRAM_HTML.contains(&format!("library('{name}'")));
        assert!(DIAGRAM_HTML.contains(&format!("'{LIB_PREFIX}' + file")));
    }
}

#[test]
fn only_known_libraries_are_served() {
    let js = |path: &str| Some(format!("var cortexLib=1;//{path}").into_bytes());
    let ok = serve_library("mermaid.js", js);
    assert_eq!(ok.status(), 200);
    assert_eq!(ok.body(), b"var cortexLib=1;//vendor/mermaid.js");
    assert_eq!(
        ok.headers()["Content-Type"],
        "text/javascript; charset=utf-8"
    );
    assert_eq!(ok.headers()["Cache-Control"], "no-store");
    assert_eq!(serve_library("marp.js", js).status(), 200);
    for name in [
        "../x",
        "other.js",
        "",
        "vendor/mermaid.js",
        "mermaid.js/",
        "mermaid.mjs",
    ] {
        assert_eq!(serve_library(name, js).status(), 404, "{name}");
    }
    // A missing bundle comes back from Tauri's resolver as index.html: still a miss.
    let html = |_: &str| Some(b"<!doctype html>".to_vec());
    assert_eq!(serve_library("mermaid.js", html).status(), 404);
    assert_eq!(serve_library("mermaid.js", |_| None).status(), 404);
}

#[test]
fn canvases_keep_versions_and_titles() {
    let dir = tempfile::tempdir().unwrap();
    let c = write(
        dir.path(),
        "conv",
        None,
        None,
        "# Plan\nStep one",
        "assistant",
    )
    .unwrap();
    assert_eq!(c.title, "Plan");
    let c2 = write(
        dir.path(),
        "conv",
        Some(&c.id),
        Some("Trip plan"),
        "# Plan\nStep two",
        "user",
    )
    .unwrap();
    assert_eq!(c2.title, "Trip plan");
    assert_eq!(c2.versions.len(), 2);
    assert_eq!(c2.content(), "# Plan\nStep two");
    // Unchanged content adds no version.
    let c3 = write(
        dir.path(),
        "conv",
        Some(&c.id),
        None,
        "# Plan\nStep two",
        "user",
    )
    .unwrap();
    assert_eq!(c3.versions.len(), 2);
    assert!(write(dir.path(), "other", Some(&c.id), None, "x", "user").is_err());
    assert_eq!(list_for(dir.path(), "conv").len(), 1);
    assert!(prompt(&list_for(dir.path(), "conv"))
        .unwrap()
        .contains("Step two"));
    assert!(prompt(&[]).is_none());
}

#[test]
fn an_app_window_frames_the_app_without_popups() {
    let page = window_html("abc", "Tip <calc>", false);
    assert!(page.contains(r#"sandbox="allow-scripts allow-forms allow-modals""#));
    assert!(!page.contains("allow-popups"));
    assert!(page.contains(r#"src="cortexapp://localhost/abc/""#));
    assert!(page.contains("<title>Tip &lt;calc&gt;</title>"));
    assert!(!page.contains("allow-same-origin"));
    assert!(window_html("abc", "x", true).contains("http://cortexapp.localhost/abc/"));
}

#[test]
fn apps_can_have_several_files() {
    let files = vec![
        AppFile {
            path: "index.html".into(),
            content: "<link rel=stylesheet href=style.css><script src=js/app.js></script>".into(),
        },
        AppFile {
            path: "style.css".into(),
            content: "body{color:red}".into(),
        },
        AppFile {
            path: "js/app.js".into(),
            content: "console.log(1)".into(),
        },
    ];
    let content = bundle(&files).unwrap();
    assert_eq!(app_files(&content).unwrap(), files);
    assert_eq!(entry(&files).unwrap().path, "index.html");
    assert_eq!(mime("js/app.js"), "text/javascript; charset=utf-8");
    assert!(app_files("<!doctype html><p>one file</p>").is_none());
    assert!(bundle(&[AppFile {
        path: "../x.html".into(),
        content: String::new()
    }])
    .is_err());
    assert!(bundle(&[AppFile {
        path: "app.js".into(),
        content: String::new()
    }])
    .is_err());
    // The ZIP holds every file; a one-file app downloads as index.html.
    let zip = app_zip(&content).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    assert_eq!(archive.len(), 3);
    assert!(archive.by_name("js/app.js").is_ok());
    let single = app_zip("<p>hi</p>").unwrap();
    assert!(zip::ZipArchive::new(std::io::Cursor::new(single))
        .unwrap()
        .by_name("index.html")
        .is_ok());
}

fn replace(find: &str, with: &str) -> Edit {
    Edit::Replace {
        find: find.into(),
        with: with.into(),
    }
}

#[test]
fn an_edit_saves_one_new_version_by_the_assistant() {
    let dir = tempfile::tempdir().unwrap();
    let c = write(
        dir.path(),
        "conv",
        None,
        None,
        "# Plan\nGo on Monday.\nBack on Friday.",
        "user",
    )
    .unwrap();
    let edited = edit(
        dir.path(),
        "conv",
        &c.id,
        None,
        &[
            replace("Monday", "Tuesday"),
            replace("Friday", "Sunday"),
            replace("# Plan", "# Trip"),
        ],
    )
    .unwrap();
    assert_eq!(edited.versions.len(), 2);
    assert_eq!(edited.versions[1].author, "assistant");
    assert_eq!(edited.content(), "# Trip\nGo on Tuesday.\nBack on Sunday.");
    // A failing edit among valid ones saves nothing.
    assert!(edit(
        dir.path(),
        "conv",
        &c.id,
        None,
        &[replace("Tuesday", "Monday"), replace("Never", "x")]
    )
    .is_err());
    assert_eq!(load(dir.path(), &c.id).unwrap(), edited);
    // A sheet takes cell edits.
    let sheet = write_kind(
        dir.path(),
        "conv",
        None,
        Some("Costs"),
        "Item,Cost\nTea,2",
        "assistant",
        Some("sheet"),
    )
    .unwrap();
    let sheet = edit(
        dir.path(),
        "conv",
        &sheet.id,
        None,
        &[Edit::SetCells {
            sheet: None,
            range: "B2".into(),
            values: vec![vec!["3".into()]],
        }],
    )
    .unwrap();
    assert_eq!(sheet.content(), "Item,Cost\nTea,3");
    assert_eq!(sheet.versions.len(), 2);
}

#[test]
fn an_edit_on_another_chats_canvas_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let c = write(
        dir.path(),
        "conv",
        None,
        None,
        "# Notes\nhello",
        "assistant",
    )
    .unwrap();
    let err = edit(dir.path(), "other", &c.id, None, &[replace("hello", "bye")]).unwrap_err();
    assert!(err.to_string().contains("another conversation"));
    assert_eq!(load(dir.path(), &c.id).unwrap().content(), "# Notes\nhello");
}

#[test]
fn an_edit_to_one_file_of_an_app_keeps_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let files = vec![
        AppFile {
            path: "index.html".into(),
            content: "<link rel=stylesheet href=style.css><h1>Hi</h1>".into(),
        },
        AppFile {
            path: "style.css".into(),
            content: "h1{color:red}".into(),
        },
    ];
    let app = write_kind(
        dir.path(),
        "conv",
        None,
        Some("App"),
        &bundle(&files).unwrap(),
        "assistant",
        Some("app"),
    )
    .unwrap();
    let edited = edit(
        dir.path(),
        "conv",
        &app.id,
        Some("style.css"),
        &[replace("red", "blue")],
    )
    .unwrap();
    let after = app_files(edited.content()).unwrap();
    assert_eq!(after[0], files[0]);
    assert_eq!(after[1].content, "h1{color:blue}");
    // Without a file name, or with an unknown one, nothing is saved.
    assert!(edit(dir.path(), "conv", &app.id, None, &[replace("Hi", "Yo")]).is_err());
    assert!(edit(
        dir.path(),
        "conv",
        &app.id,
        Some("x.js"),
        &[replace("Hi", "Yo")]
    )
    .is_err());
    assert_eq!(load(dir.path(), &app.id).unwrap().versions.len(), 2);
}

/// The artifact behind a canvas.
fn stored(dir: &Path, id: &str) -> Envelope {
    ArtifactStore::local(dir)
        .load(&id.parse().unwrap())
        .unwrap()
}

#[test]
fn an_edit_is_one_version_in_the_store() {
    let dir = tempfile::tempdir().unwrap();
    let c = write(
        dir.path(),
        "conv",
        None,
        None,
        "# Plan\nWe leave on Monday.",
        "assistant",
    )
    .unwrap();
    let before = stored(dir.path(), &c.id);
    assert_eq!(before.artifact_type, ArtifactType::Document);
    assert_eq!(before.source.path.as_str(), "source/document.md");
    assert_eq!(before.source.media_type.as_str(), "text/markdown");
    assert_eq!(
        before
            .provenance
            .origin
            .as_ref()
            .unwrap()
            .chat_id
            .as_ref()
            .unwrap()
            .as_str(),
        "conv"
    );
    assert_eq!(before.provenance.ai_generated, AiGenerated::Generated);
    edit(
        dir.path(),
        "conv",
        &c.id,
        None,
        &[replace("Monday", "Tuesday")],
    )
    .unwrap();
    let after = stored(dir.path(), &c.id);
    assert_eq!(after.versions.len(), 2);
    assert_eq!(after.versions[1].author.id.as_str(), "agent:assistant");
    assert_eq!(after.versions[1].parents, vec![after.versions[0].id]);
    let canvas = load(dir.path(), &c.id).unwrap();
    assert_eq!(canvas.versions[0].content, "# Plan\nWe leave on Monday.");
    assert_eq!(canvas.content(), "# Plan\nWe leave on Tuesday.");
    assert_eq!(canvas.versions[1].author, "assistant");
    // A user's save is the user's version.
    let saved = write(
        dir.path(),
        "conv",
        Some(&c.id),
        None,
        "# Plan\nMine.",
        "user",
    )
    .unwrap();
    assert_eq!(saved.versions[2].author, "user");
    assert_eq!(
        stored(dir.path(), &c.id).versions[2].author.id.as_str(),
        "user:local"
    );
}

#[test]
fn history_is_not_capped() {
    let dir = tempfile::tempdir().unwrap();
    let c = write(
        dir.path(),
        "conv",
        None,
        Some("Log"),
        "entry 0",
        "assistant",
    )
    .unwrap();
    for n in 1..=55 {
        write(
            dir.path(),
            "conv",
            Some(&c.id),
            None,
            &format!("entry {n}"),
            "user",
        )
        .unwrap();
    }
    let canvas = load(dir.path(), &c.id).unwrap();
    assert_eq!(canvas.versions.len(), 56);
    assert_eq!(canvas.versions[0].content, "entry 0");
    // Lists carry every version's time but only the current text.
    let listed = list_for(dir.path(), "conv");
    assert_eq!(listed[0].versions.len(), 56);
    assert_eq!(listed[0].content(), "entry 55");
    assert!(listed[0].versions[0].content.is_empty());
}

#[test]
fn a_multi_file_app_is_stored_as_files() {
    let dir = tempfile::tempdir().unwrap();
    let files = vec![
        AppFile {
            path: "main.html".into(),
            content: "<script src=js/app.js></script>".into(),
        },
        AppFile {
            path: "js/app.js".into(),
            content: "console.log(1)".into(),
        },
        AppFile {
            path: "about.html".into(),
            content: "<p>About</p>".into(),
        },
    ];
    let app = write_kind(
        dir.path(),
        "conv",
        None,
        Some("App"),
        &bundle(&files).unwrap(),
        "assistant",
        Some("app"),
    )
    .unwrap();
    let envelope = stored(dir.path(), &app.id);
    assert_eq!(envelope.source.path.as_str(), "source/main.html");
    assert_eq!(envelope.assets.as_ref().unwrap().len(), 2);
    let folder = ArtifactStore::local(dir.path())
        .root()
        .join("artifacts")
        .join(envelope.created_at.at().format("%Y").to_string())
        .join(&app.id);
    assert_eq!(
        std::fs::read_to_string(folder.join("source/js/app.js")).unwrap(),
        "console.log(1)"
    );
    // Read back, the entry page is still the one the app opens on.
    let back = app_files(load(dir.path(), &app.id).unwrap().content()).unwrap();
    assert_eq!(entry(&back).unwrap().path, "main.html");
    let mut sorted = back.clone();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    let mut want = files.clone();
    want.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(sorted, want);
    let page = serve(dir.path(), &format!("/{}/", app.id));
    assert_eq!(page.body(), b"<script src=js/app.js></script>");
    // A path the store cannot hold is refused, naming it.
    let bad = bundle(&[AppFile {
        path: "a:b.html".into(),
        content: String::new(),
    }])
    .unwrap();
    let err = write_kind(
        dir.path(),
        "conv",
        None,
        None,
        &bad,
        "assistant",
        Some("app"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("a:b.html"), "{err}");
}

#[test]
fn old_canvas_files_are_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let old = crate::chat::store::chat_dir(dir.path()).join("canvases");
    std::fs::create_dir_all(&old).unwrap();
    let id = "5f0c1b8e-2f43-4a51-9d3e-0c8f7c1d2a3b";
    let file = old.join(format!("{id}.json"));
    let text = r#"{"id":"5f0c1b8e-2f43-4a51-9d3e-0c8f7c1d2a3b","conversationId":"conv","title":"Old","kind":"document","versions":[{"content":"old","author":"user","at":"2026-01-01T00:00:00Z"}]}"#;
    std::fs::write(&file, text).unwrap();
    assert!(list_all(dir.path()).is_empty());
    assert!(list_for(dir.path(), "conv").is_empty());
    assert!(load(dir.path(), id).is_err());
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        text,
        "left as it was"
    );
}
