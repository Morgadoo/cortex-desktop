use super::*;
use crate::chat::artifacts::ContentFile;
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
    // No remote host anywhere: scripts, styles and fonts come from the app or inline, never a
    // CDN or Google Fonts, so an app makes no network call nobody configured.
    for d in APP_CSP.split(';').map(str::trim) {
        for source in d.split_whitespace().skip(1) {
            assert!(
                !source.contains("://") || source == "http://cortexapp.localhost",
                "{d}"
            );
            assert!(!["https:", "http:", "*"].contains(&source), "{d}");
        }
    }
    for name in ["script-src", "style-src", "font-src"] {
        assert!(!directive(APP_CSP, name).contains("https"), "{name}");
    }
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
    // A flowchart refused for its brackets is mended before it is drawn (R2.43).
    assert!(DIAGRAM_HTML.contains("await parses(quoteLabels(code))"));
    assert!(!DIAGRAM_HTML.contains("https://"));
    assert!(!DIAGRAM_HTML.contains("http://"));
    // Every bundled library but the editor's and the mini apps' is the diagram frame's.
    for name in LIBRARIES
        .iter()
        .filter(|name| !matches!(**name, "editor.js" | "chart.js" | "d3.js"))
    {
        assert!(DIAGRAM_HTML.contains(&format!("library('{name}'")));
        assert!(DIAGRAM_HTML.contains(&format!("'{LIB_PREFIX}' + file")));
    }
}

#[test]
fn the_editor_page_has_its_own_closed_policy() {
    let page = serve(Path::new("/nonexistent"), "/_editor/");
    assert_eq!(page.status(), 200);
    let csp = page.headers()["Content-Security-Policy"].to_str().unwrap();
    assert_eq!(csp, EDITOR_CSP);
    for (name, value) in [
        ("default-src", "'none'"),
        ("connect-src", "'none'"),
        ("frame-src", "'none'"),
        ("form-action", "'none'"),
        (
            "script-src",
            "cortexapp: http://cortexapp.localhost 'unsafe-inline'",
        ),
        (
            "img-src",
            "cortexapp: http://cortexapp.localhost data: blob:",
        ),
    ] {
        assert_eq!(directive(csp, name), value, "{name}");
    }
    // The only host is the app's own (Windows' spelling of its scheme).
    assert!(!csp
        .replace("http://cortexapp.localhost", "")
        .contains("http"));
    // The page loads the bundled editor from the app and nothing from elsewhere.
    let html = String::from_utf8_lossy(page.body()).into_owned();
    assert_eq!(html, EDITOR_HTML);
    assert!(html.contains(&format!("'{LIB_PREFIX}editor.js'")));
    assert!(html.contains("cortexEditor.start()"));
    assert!(!html.contains("https://") && !html.contains("http://"));
}

#[test]
fn the_editor_library_is_served() {
    let js = |path: &str| Some(format!("var cortexEditor=1;//{path}").into_bytes());
    let ok = serve_library("editor.js", js);
    assert_eq!(ok.status(), 200);
    assert!(String::from_utf8_lossy(ok.body()).ends_with("//vendor/editor.js"));
    // Tauri's answer for a missing file (the app's index.html) is not a library.
    let html = |_: &str| Some(b"<!doctype html>".to_vec());
    assert_eq!(serve_library("editor.js", html).status(), 404);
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
    // The libraries mini apps may load.
    assert_eq!(serve_library("chart.js", js).status(), 200);
    assert_eq!(serve_library("d3.js", js).status(), 200);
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
    assert_eq!(c.versions[0].id, c2.versions[0].id);
    assert_ne!(c2.versions[0].id, c2.versions[1].id);
    let reloaded = load(dir.path(), &c.id).unwrap();
    let wire = serde_json::to_value(&reloaded).unwrap();
    assert_eq!(
        wire["versions"][0]["id"],
        c.versions[0].id.unwrap().to_string()
    );
    assert_eq!(
        wire["versions"][1]["id"],
        c2.versions[1].id.unwrap().to_string()
    );
    // A response from an older build has no version IDs. Deserializing it must not invent
    // identities that a recorded link could accidentally match.
    let mut legacy = wire.clone();
    for version in legacy["versions"].as_array_mut().unwrap() {
        version.as_object_mut().unwrap().remove("id");
    }
    let decoded: Canvas = serde_json::from_value(legacy).unwrap();
    assert!(decoded.versions.iter().all(|version| version.id.is_none()));
    let legacy_wire = serde_json::to_value(decoded).unwrap();
    assert!(legacy_wire["versions"]
        .as_array()
        .unwrap()
        .iter()
        .all(|version| version.get("id").is_none()));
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
    let page = window_html("abc", "Tip <calc>", None, false);
    assert!(page.contains(r#"sandbox="allow-scripts allow-forms allow-modals allow-pointer-lock""#));
    assert!(!page.contains("allow-popups"));
    assert!(page.contains(r#"src="cortexapp://localhost/abc/""#));
    assert!(page.contains("<title>Tip &lt;calc&gt;</title>"));
    assert!(!page.contains("allow-same-origin"));
    assert!(!page.contains("<p>"));
    assert!(window_html("abc", "x", None, true).contains("http://cortexapp.localhost/abc/"));
}

#[test]
fn an_app_window_says_how_to_get_a_captured_mouse_back() {
    let page = window_html("abc", "Game", Some("Press Esc <now>"), false);
    assert!(page.contains("<body><p>Press Esc &lt;now&gt;</p><iframe "));
    let dir = tempfile::tempdir().unwrap();
    crate::chat::ui_language::remember_shown(dir.path(), "pt");
    assert_eq!(mouse_hint(dir.path(), "<p>a tip calculator</p>"), None);
    let hint = mouse_hint(dir.path(), "canvas.requestPointerLock()").unwrap();
    assert_ne!(hint, "Press Esc to get your mouse back.");
    assert!(hint.contains("Esc"), "{hint}");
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

#[test]
fn a_diagram_is_stored_as_mermaid() {
    let dir = tempfile::tempdir().unwrap();
    let c = write_kind(
        dir.path(),
        "conv",
        None,
        Some("Flow"),
        "graph TD\n  A --> B",
        "assistant",
        Some("diagram"),
    )
    .unwrap();
    assert_eq!(c.kind, "diagram");
    let e = stored(dir.path(), &c.id);
    assert_eq!(e.artifact_type, ArtifactType::Diagram);
    assert_eq!(e.source.path.as_str(), "source/diagram.mmd");
    assert_eq!(e.source.format.as_str(), "mermaid");
    assert_eq!(e.source.media_type.as_str(), "text/vnd.mermaid");
    // Edited like a document, one version per call.
    edit(dir.path(), "conv", &c.id, None, &[replace("B", "C")]).unwrap();
    let after = load(dir.path(), &c.id).unwrap();
    assert_eq!(after.versions.len(), 2);
    assert_eq!(after.content(), "graph TD\n  A --> C");
    assert!(list_for(dir.path(), "conv")
        .iter()
        .any(|c| c.kind == "diagram"));
}

const DECK: &str = "---\nmarp: true\npaginate: true\n---\n\n# Plano trimestral\n\n- Objetivos\n\n---\n\n# Números\n\n- Vendas\n\n---\n\n# Riscos\n\n---\n\n# Próximos passos\n";

#[test]
fn a_presentation_is_stored_as_marp_markdown() {
    let dir = tempfile::tempdir().unwrap();
    let c = write_kind(
        dir.path(),
        "conv",
        None,
        None,
        DECK,
        "assistant",
        Some("slides"),
    )
    .unwrap();
    assert_eq!(c.kind, "slides");
    // The title comes from the first slide, not the front matter.
    assert_eq!(c.title, "Plano trimestral");
    let e = stored(dir.path(), &c.id);
    assert_eq!(e.artifact_type, ArtifactType::Slides);
    assert_eq!(e.source.path.as_str(), "source/slides.md");
    assert_eq!(e.source.format.as_str(), "marp");
    assert_eq!(e.source.media_type.as_str(), "text/markdown");
    assert_eq!(load(dir.path(), &c.id).unwrap().content(), DECK);
    // A targeted edit on the Markdown: one version, only the title changed.
    edit(
        dir.path(),
        "conv",
        &c.id,
        None,
        &[replace("# Riscos", "# Riscos e mitigação")],
    )
    .unwrap();
    let after = load(dir.path(), &c.id).unwrap();
    assert_eq!(after.versions.len(), 2);
    assert_eq!(after.versions[1].author, "assistant");
    assert_eq!(
        after.content(),
        DECK.replace("# Riscos", "# Riscos e mitigação")
    );
    // The model sees it, with its kind.
    let listed = list_for(dir.path(), "conv");
    let prompt = prompt(&listed).unwrap();
    assert!(prompt.contains("kind=\"slides\""), "{prompt}");
    assert!(prompt.contains("# Riscos e mitigação"));
}

#[test]
fn a_code_file_takes_its_language_extension() {
    let dir = tempfile::tempdir().unwrap();
    let c = write_code(
        dir.path(),
        "conv",
        None,
        Some("Fizz"),
        "print('fizz')",
        "assistant",
        Some("code"),
        Some("Python"),
    )
    .unwrap();
    assert_eq!(c.kind, "code");
    assert_eq!(c.language, "python");
    let e = stored(dir.path(), &c.id);
    assert_eq!(e.artifact_type, ArtifactType::Code);
    assert_eq!(e.source.path.as_str(), "source/code.py");
    // A rewrite keeps the language; an unknown one is plain text.
    let again = write(
        dir.path(),
        "conv",
        Some(&c.id),
        None,
        "print(1)",
        "assistant",
    )
    .unwrap();
    assert_eq!(again.language, "python");
    assert_eq!(
        stored(dir.path(), &c.id).source.path.as_str(),
        "source/code.py"
    );
    let other = write_code(
        dir.path(),
        "conv",
        None,
        None,
        "x",
        "assistant",
        Some("code"),
        Some("!!"),
    )
    .unwrap();
    assert_eq!(other.language, "");
    assert_eq!(
        stored(dir.path(), &other.id).source.path.as_str(),
        "source/code.txt"
    );
}

#[test]
fn undo_adds_a_version_equal_to_the_previous() {
    let dir = tempfile::tempdir().unwrap();
    let c = write(dir.path(), "conv", None, None, "# Plan\nMonday.", "user").unwrap();
    edit(
        dir.path(),
        "conv",
        &c.id,
        None,
        &[replace("Monday", "Tuesday")],
    )
    .unwrap();
    let undone = restore(dir.path(), &c.id, 1).unwrap();
    assert_eq!(undone.versions.len(), 3);
    assert_eq!(undone.content(), "# Plan\nMonday.");
    assert_eq!(undone.versions[2].author, "user");
    // The model's version stays in the history.
    assert_eq!(undone.versions[1].content, "# Plan\nTuesday.");
    assert_eq!(undone.versions[1].author, "assistant");
    let e = stored(dir.path(), &c.id);
    assert_eq!(e.versions[2].content_hash, e.versions[0].content_hash);
    // Restoring the current version adds nothing; one that does not exist is an error.
    assert_eq!(restore(dir.path(), &c.id, 3).unwrap().versions.len(), 3);
    assert!(restore(dir.path(), &c.id, 9).is_err());
    assert!(restore(dir.path(), &c.id, 0).is_err());
}

#[test]
fn accepting_keeps_the_model_version() {
    // Accepting saves nothing: the model's version is already the current one.
    let dir = tempfile::tempdir().unwrap();
    let c = write(dir.path(), "conv", None, None, "One.", "user").unwrap();
    edit(dir.path(), "conv", &c.id, None, &[replace("One", "Two")]).unwrap();
    let now = load(dir.path(), &c.id).unwrap();
    assert_eq!(now.versions.len(), 2);
    assert_eq!(now.content(), "Two.");
    assert_eq!(now.versions[1].author, "assistant");
}

/// A tiny PNG's first bytes: enough for the type, not a real picture.
const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 1, 2, 3];

#[test]
fn an_image_artifact_is_served_by_version() {
    let dir = tempfile::tempdir().unwrap();
    let image = create_image(dir.path(), "conv", "A red fox", "png", PNG.to_vec()).unwrap();
    assert_eq!(image.kind, "image");
    assert_eq!(image.title, "A red fox");
    assert_eq!(image.content(), "image.png");
    let e = stored(dir.path(), &image.id);
    assert_eq!(e.artifact_type, ArtifactType::Image);
    assert_eq!(e.source.media_type.as_str(), "image/png");
    assert_eq!(e.provenance.ai_generated, AiGenerated::Generated);
    for path in [format!("/{}/", image.id), format!("/{}/1", image.id)] {
        let served = serve(dir.path(), &path);
        assert_eq!(served.status(), 200, "{path}");
        assert_eq!(served.headers()["Content-Type"], "image/png");
        assert_eq!(served.body().as_slice(), PNG);
    }
    assert_eq!(serve(dir.path(), &format!("/{}/2", image.id)).status(), 404);
    assert_eq!(serve(dir.path(), &format!("/{}/x", image.id)).status(), 404);
    // Not text: no rewrite or edit, and the prompt names it without its file.
    assert!(write(dir.path(), "conv", Some(&image.id), None, "x", "assistant").is_err());
    assert!(prompt(&list_for(dir.path(), "conv"))
        .unwrap()
        .contains("(image)"));
    assert!(create_image(dir.path(), "conv", "x", "exe", PNG.to_vec()).is_err());
}

#[test]
fn restoring_an_image_is_byte_identical() {
    let dir = tempfile::tempdir().unwrap();
    let image = create_image(dir.path(), "conv", "Fox", "png", PNG.to_vec()).unwrap();
    // A second version, as a later edit would save it, then back to the first.
    let store = ArtifactStore::local(dir.path());
    let e = stored(dir.path(), &image.id);
    let mut other = PNG.to_vec();
    other.push(9);
    store
        .save(
            &e.id,
            Save {
                source: e.source.clone(),
                files: vec![ContentFile {
                    path: e.source.path.clone().into(),
                    media_type: e.source.media_type.clone(),
                    bytes: other,
                }],
                author: stored::actor("assistant"),
                message: None,
                title: None,
            },
        )
        .unwrap();
    let back = restore(dir.path(), &image.id, 1).unwrap();
    assert_eq!(back.versions.len(), 3);
    assert_eq!(version_file(dir.path(), &image.id, None).unwrap().1, PNG);
    assert_eq!(
        version_file(dir.path(), &image.id, Some(2))
            .unwrap()
            .1
            .len(),
        PNG.len() + 1
    );
}

#[test]
fn an_app_snapshot_is_served_without_scripts_or_network() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let one = write_kind(
        d,
        "c",
        None,
        Some("Timer"),
        "<!doctype html><html><head><link rel=stylesheet href=https://cdn.jsdelivr.net/x.css></head><body><h1>Timer</h1><script>start()</script></body></html>",
        "assistant",
        Some("app"),
    )
    .unwrap();
    let page = serve(d, &format!("/snapshot/{}/?v=0", one.id));
    assert_eq!(page.status(), 200);
    assert_eq!(
        page.headers()["Content-Security-Policy"],
        snapshot::SNAPSHOT_CSP
    );
    assert_eq!(page.headers()["Cache-Control"], "no-store");
    let html = String::from_utf8_lossy(page.body()).to_string();
    assert!(
        html.contains("<h1>Timer</h1>") && !html.contains("<script"),
        "{html}"
    );

    let files = bundle(&[
        AppFile {
            path: "index.html".into(),
            content: "<link rel=stylesheet href=style.css><p>Board</p><script src=app.js></script>"
                .into(),
        },
        AppFile {
            path: "style.css".into(),
            content: "p{color:teal}".into(),
        },
        AppFile {
            path: "app.js".into(),
            content: "alert(1)".into(),
        },
    ])
    .unwrap();
    let many = write_kind(
        d,
        "c",
        None,
        Some("Board"),
        &files,
        "assistant",
        Some("app"),
    )
    .unwrap();
    let base = format!("/snapshot/{}", many.id);
    assert!(!String::from_utf8_lossy(serve(d, &format!("{base}/")).body()).contains("<script"));
    assert_eq!(serve(d, &format!("{base}/style.css")).status(), 200);
    assert_eq!(
        serve(d, &format!("{base}/app.js")).status(),
        404,
        "no script file"
    );
    assert_eq!(serve(d, &format!("{base}/missing.css")).status(), 404);
    let doc = write(d, "c", None, None, "# Notes", "assistant").unwrap();
    assert_eq!(
        serve(d, &format!("/snapshot/{}/", doc.id)).status(),
        404,
        "only apps"
    );
    assert_eq!(serve(d, "/snapshot/../x").status(), 404);
}

#[test]
fn embedded_images_are_shortened_in_the_prompt() {
    let text = "# Plan\n\n![Map](data:image/png;base64,AAAABBBBCCCC) and ![b](data:image/gif;base64,R0lG)\n\n[site](https://x.pt)";
    assert_eq!(
        without_data_urls(text),
        "# Plan\n\n![Map](data:…) and ![b](data:…)\n\n[site](https://x.pt)"
    );
}

#[test]
fn a_worker_s_artifact_belongs_to_its_parent_chat() {
    let dir = tempfile::tempdir().unwrap();
    let parent = "1f71b68f-115a-4aa2-b11b-229a06748d08";
    let worker = crate::chat::store::worker_id(parent);
    let origin = origin_of(dir.path(), &worker).unwrap();
    assert_eq!(origin.chat_id.unwrap().as_str(), parent);
    let made = write(
        dir.path(),
        &worker,
        None,
        Some("Notes"),
        "# Notes",
        "assistant",
    )
    .unwrap();
    assert!(list_for(dir.path(), parent).iter().any(|c| c.id == made.id));
}

#[test]
fn the_version_asked_for_is_the_one_served_with_its_own_files() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let save = |id: Option<&str>, content: &str| {
        write_kind(dir, "c", id, Some("App"), content, "assistant", Some("app"))
            .unwrap()
            .id
    };
    let get = |path: String| {
        let response = serve(dir, &path);
        (
            response.status().as_u16(),
            String::from_utf8_lossy(response.body()).into_owned(),
        )
    };

    let one = save(None, "<!doctype html><p>first</p>");
    save(Some(&one), "<!doctype html><p>second</p>");
    assert!(get(format!("/{one}/")).1.contains("second"));
    assert!(get(format!("/{one}@1/")).1.contains("first"));
    assert!(get(format!("/{one}@2/")).1.contains("second"));
    for missing in ["3", "0", "x", ""] {
        assert_eq!(get(format!("/{one}@{missing}/")).0, 404, "{missing}");
    }

    let files = |word: &str| {
        serde_json::json!({ "appFiles": [
            { "path": "index.html", "content": format!("<!doctype html><p>{word}</p>") },
            { "path": "js/app.js", "content": format!("// {word}") },
        ] })
        .to_string()
    };
    let many = save(None, &files("old"));
    save(Some(&many), &files("new"));
    assert!(get(format!("/{many}@1/")).1.contains("old"));
    assert_eq!(get(format!("/{many}@1/js/app.js")), (200, "// old".into()));
    assert_eq!(get(format!("/{many}/js/app.js")), (200, "// new".into()));
}
