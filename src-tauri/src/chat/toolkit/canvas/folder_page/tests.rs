use super::*;
use std::path::PathBuf;

const CHAT: &str = "c1";

fn folder() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let work = crate::chat::sandbox::workspace(dir.path(), CHAT).unwrap();
    std::fs::create_dir_all(work.join("game")).unwrap();
    (dir, work)
}

fn page(body: &str) -> String {
    let filler = "x".repeat(SMALLEST);
    format!("<!doctype html><html><head><title> My  app </title></head><body>{body}<!-- {filler} --></body></html>")
}

#[test]
fn a_page_comes_with_the_local_files_it_uses() {
    let (dir, work) = folder();
    let write =
        |name: &str, text: &str| std::fs::write(work.join("game").join(name), text).unwrap();
    write(
        "index.html",
        &page("<link href='look.css'><script type=module src='main.js'></script>"),
    );
    write("look.css", "body{}");
    write("main.js", "import './rules.js'");
    write("rules.js", "export {}");
    write("check.js", "// a test of mine");
    let since = SystemTime::now() - std::time::Duration::from_secs(60);
    assert_eq!(
        left_behind(dir.path(), CHAT, since).as_deref(),
        Some("game/index.html")
    );
    let app = app_of(dir.path(), CHAT, "game/index.html").unwrap();
    let mut paths: Vec<String> = super::super::app_files(&app)
        .unwrap()
        .into_iter()
        .map(|f| f.path)
        .collect();
    paths.sort();
    assert_eq!(paths, ["index.html", "look.css", "main.js", "rules.js"]);
}

#[test]
fn only_a_page_of_this_turn_that_is_the_result_is_taken() {
    let (dir, work) = folder();
    let past = SystemTime::now() - std::time::Duration::from_secs(60);
    let left = |since| left_behind(dir.path(), CHAT, since);
    std::fs::write(work.join("one.html"), page("")).unwrap();
    assert_eq!(left(past).as_deref(), Some("one.html"));
    assert_eq!(
        left(SystemTime::now() + std::time::Duration::from_secs(60)),
        None,
        "from an earlier turn"
    );
    std::fs::write(work.join("two.html"), page("")).unwrap();
    assert_eq!(left(past), None, "two pages, and neither is the index");
    std::fs::remove_file(work.join("two.html")).unwrap();
    std::fs::write(work.join("one.html"), "<html><body>Test</body></html>").unwrap();
    assert_eq!(left(past), None, "an example");
    std::fs::write(work.join("one.html"), page("")).unwrap();
    std::fs::write(work.join("package.json"), "{}").unwrap();
    assert_eq!(left(past), None, "a part of a project");
}

#[test]
fn a_page_made_before_the_turn_is_not_taken_when_it_changes() {
    let (dir, work) = folder();
    let pause = || std::thread::sleep(std::time::Duration::from_millis(50));
    std::fs::write(work.join("index.html"), page("old")).unwrap();
    pause();
    let since = SystemTime::now();
    pause();
    std::fs::write(work.join("index.html"), page("changed")).unwrap();
    let changed = std::fs::metadata(work.join("index.html")).unwrap();
    assert!(changed.modified().unwrap() >= since, "it did change");
    assert_eq!(left_behind(dir.path(), CHAT, since), None);
    std::fs::write(work.join("new.html"), page("new")).unwrap();
    let left = left_behind(dir.path(), CHAT, since);
    assert_eq!(left.as_deref(), Some("new.html"));
}

#[test]
fn a_page_or_an_app_over_the_size_limit_is_refused() {
    let (dir, work) = folder();
    let past = SystemTime::now() - std::time::Duration::from_secs(60);
    let big = "x".repeat(FILE_BYTES as usize);
    std::fs::write(work.join("index.html"), page(&big)).unwrap();
    assert!(app_of(dir.path(), CHAT, "index.html").is_err());
    assert_eq!(left_behind(dir.path(), CHAT, past), None);
    // Files within the limit that together are over it.
    let names: Vec<String> = (0..5).map(|n| format!("part{n}.js")).collect();
    std::fs::write(work.join("index.html"), page(&names.join(" "))).unwrap();
    for name in &names {
        std::fs::write(work.join(name), &big[1..]).unwrap();
    }
    let refused = app_of(dir.path(), CHAT, "index.html").unwrap_err();
    assert!(refused.to_string().contains("too big"), "{refused}");
    assert_eq!(left_behind(dir.path(), CHAT, past), None);
}

#[cfg(unix)]
#[test]
fn a_link_that_leaves_the_folder_is_not_part_of_the_app() {
    let (dir, work) = folder();
    let secret = dir.path().join("secret.js");
    std::fs::write(&secret, "const key = 'secret'").unwrap();
    let scripts = "<script src='data.js'></script><script src='far/secret.js'></script>";
    std::fs::write(work.join("index.html"), page(scripts)).unwrap();
    std::os::unix::fs::symlink(&secret, work.join("data.js")).unwrap();
    std::os::unix::fs::symlink(dir.path(), work.join("far")).unwrap();
    let app = app_of(dir.path(), CHAT, "index.html").unwrap();
    assert!(!app.contains("const key"), "the page alone: {app}");
}

#[cfg(unix)]
#[test]
fn nothing_outside_the_folder_is_read() {
    let (dir, work) = folder();
    let secret = dir.path().join("secret.html");
    std::fs::write(&secret, page("secret")).unwrap();
    std::os::unix::fs::symlink(&secret, work.join("link.html")).unwrap();
    std::os::unix::fs::symlink(dir.path(), work.join("out")).unwrap();
    std::fs::hard_link(&secret, work.join("hard.html")).unwrap();
    for path in [
        "link.html",
        "out/secret.html",
        "hard.html",
        "../../../secret.html",
        "/etc/passwd",
        "",
    ] {
        assert!(app_of(dir.path(), CHAT, path).is_err(), "{path} was read");
    }
}

#[test]
fn what_an_app_loads_from_the_internet_is_named() {
    let of = |page: &str| from_the_internet(page);
    let remote = "https://unpkg.com/pixi.js@8.0.0/dist/pixi.mjs";
    assert_eq!(
        of(&format!(
            r#"<script type="importmap">{{"imports":{{"pixi.js":"{remote}"}}}}</script>"#
        )),
        [remote]
    );
    assert_eq!(
        of(&format!(r#"<script src="{remote}"></script>"#)),
        [remote]
    );
    assert_eq!(
        of("<script>import * as T from 'https://esm.sh/pixi.js'</script>"),
        ["https://esm.sh/pixi.js"]
    );
    let files = [AppFile {
        path: "index.html".into(),
        content: format!(r#"<script src="{remote}"></script>"#),
    }];
    assert_eq!(of(&bundle(&files).unwrap()), [remote]);
    // three.js comes with Cortex, its add-ons do not.
    let map = r#"<script type="importmap">{"imports":{"three":"https://unpkg.com/three@0.160.0/build/three.module.js","three/addons/":"https://unpkg.com/three@0.160.0/examples/jsm/"}}</script>"#;
    assert_eq!(of(map), ["https://unpkg.com/three@0.160.0/examples/jsm/"]);
    // A library that comes with Cortex, a link to follow and a name in a drawing load nothing.
    for fine in [
        r#"<script src="https://cdn.jsdelivr.net/npm/chart.js@4"></script>"#,
        r#"<script src="https://cdnjs.cloudflare.com/ajax/libs/three.js/r128/three.min.js"></script>"#,
        r#"<a href="https://example.org/app.js">Source</a>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#,
    ] {
        assert!(of(fine).is_empty(), "{fine}");
    }
}

#[test]
fn a_page_names_itself() {
    assert_eq!(title_of(&page("")).as_deref(), Some("My app"));
    assert_eq!(title_of("<html></html>"), None);
}
