//! What a call needs before it runs, and a render that is held to its folder and off the network.

use std::path::PathBuf;

use super::testing::*;
use super::*;

const CHAT: &str = "chat-1";

#[test]
fn names_and_checks() {
    assert_eq!(slug("Q3 Sales — chart!"), "q3-sales-chart");
    assert!(slug("  ").starts_with("animation-"));
    assert!(check_html("<div data-composition-id=\"main\" data-duration=\"5\" data-no-timeline></div><script>t.animate([{opacity:0},{opacity:1}],{duration:1000,fill:'both'})</script>").is_ok());
    assert!(check_html("<div data-duration=\"5\"></div>")
        .unwrap_err()
        .to_string()
        .contains("data-composition-id"));
    assert!(
        check_html("<div data-composition-id=\"main\" data-duration=\"5\"></div>")
            .unwrap_err()
            .to_string()
            .contains("data-no-timeline")
    );
}

#[test]
fn a_call_that_cannot_be_made_is_refused_before_anything_is_written() {
    let dir = tempfile::tempdir().unwrap();
    for (args, why) in [
        (json!({ "engine": "html" }), "source"),
        (json!({ "engine": "html", "source": "<p>x" }), "data-"),
        (json!({ "engine": "manim", "source": "x = 1" }), "Main"),
        (json!({ "engine": "flash", "source": "x" }), "Unknown"),
    ] {
        let refused = job(dir.path(), &args).unwrap_err().to_string();
        assert!(refused.contains(why), "{refused}");
    }
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    let mut gif = call("manim");
    gif["format"] = json!("gif");
    assert_eq!(job(dir.path(), &gif).unwrap().format, "mp4");
    let mut webm = call("html");
    webm["format"] = json!("webm");
    assert_eq!(job(dir.path(), &webm).unwrap().format, "webm");
}

#[cfg(unix)]
async fn render(config_dir: &Path, engine: &str) -> Outcome {
    match job(config_dir, &call(engine)) {
        Ok(job) => make(config_dir, CHAT, &job).await,
        Err(e) => Outcome::err(e),
    }
}

/// Both engines, in the sandbox where there is one and without it: the video is kept, the
/// renderer gets nothing of the app's environment, and it is downloaded once.
#[cfg(unix)]
#[tokio::test]
async fn both_engines_render_with_and_without_a_sandbox() {
    for sandboxed in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        fake_programs(d, "");
        if !sandboxed {
            without_sandbox(d);
        }
        for engine in ["html", "manim", "html"] {
            let out = render(d, engine).await;
            assert!(!out.is_error, "{engine}: {}", out.text);
            let v: Value = serde_json::from_str(&out.text).unwrap();
            assert_eq!(v["isolated"], sandboxed && render::isolated(d));
            let workspace = crate::chat::sandbox::workspace(d, CHAT).unwrap();
            let video = workspace.join(v["file"].as_str().unwrap());
            assert_eq!(std::fs::read_to_string(video).unwrap(), "video\n");
            let env = std::fs::read_to_string(folder(d, CHAT).join("env.txt")).unwrap();
            for var in ["CARGO", "DBUS_SESSION_BUS_ADDRESS", "XDG_RUNTIME_DIR"] {
                assert!(!env.lines().any(|l| l == var), "{var} reached {engine}");
            }
            let ran = std::fs::read_to_string(folder(d, CHAT).join("ran.txt")).unwrap();
            assert_eq!(
                ran.contains("--refuse-outside-files"),
                engine == "html",
                "{ran}"
            );
        }
        let downloads = downloads(d);
        assert_eq!(downloads.len(), 2, "{downloads:?}");
        assert!(downloads[0].starts_with("npm ci --ignore-scripts"));
        assert_eq!(downloads[1], "browser 0");
        // Neither the download's nor the render's scratch folder is left behind.
        let kept = std::fs::read_dir(d.join("cache/renderers")).unwrap();
        assert_eq!(kept.count(), 1);
    }
}

/// With Privado on nothing starts that would download, or that nothing would keep off the
/// network; a renderer already here still works in the sandbox. Settings that cannot be read
/// count as Privado on.
#[cfg(unix)]
#[tokio::test]
async fn privado_starts_nothing_that_would_leave_this_computer() {
    let damaged = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(damaged.path().join("chat")).unwrap();
    std::fs::write(damaged.path().join("chat/providers.json"), "{ damaged").unwrap();
    for dir in [egress::private_folder(true), damaged] {
        let d = dir.path();
        fake_programs(d, "");
        if render::isolated(d) {
            let refused = render(d, "html").await;
            assert!(refused.is_error);
            assert!(
                refused.text.contains("[privado-blocked:program-download]"),
                "{}",
                refused.text
            );
            assert!(!render(d, "manim").await.is_error);
        }
        assert!(downloads(d).is_empty(), "nothing was downloaded");

        // As downloaded before Privado was turned on.
        let copy = d.join(format!(
            "cache/renderers/hyperframes-{}",
            hyperframes::VERSION
        ));
        for (folder, file) in [
            ("node_modules/hyperframes/bin", "hyperframes.mjs"),
            ("browser/chrome/build", "chrome-headless-shell"),
        ] {
            std::fs::create_dir_all(copy.join(folder)).unwrap();
            std::fs::write(copy.join(folder).join(file), "x").unwrap();
        }
        if render::isolated(d) {
            let out = render(d, "html").await;
            assert!(!out.is_error, "{}", out.text);
        }
        let made = videos(d, CHAT);
        without_sandbox(d);
        for engine in ["html", "manim"] {
            let refused = render(d, engine).await;
            assert!(refused.is_error && refused.text.contains("no sandbox"));
        }
        assert_eq!(videos(d, CHAT), made);
        assert!(downloads(d).is_empty());
    }
}

/// Privado turned on while the user was being asked still holds.
#[cfg(unix)]
#[tokio::test]
async fn privado_turned_on_after_the_question_still_holds() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fake_programs(d, "");
    let asked = job(d, &call("html")).unwrap();
    let mut file = crate::chat::providers::load(d);
    file.profiles.private = true;
    crate::chat::providers::save(d, &file).unwrap();
    assert!(make(d, CHAT, &asked).await.is_error);
    assert!(downloads(d).is_empty());
    assert!(!folder(d, CHAT).exists());
}

/// Privado turned on during the first of the two downloads: the second one does not start.
#[cfg(unix)]
#[tokio::test]
async fn privado_turned_on_during_a_download_starts_no_other() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fake_programs(d, "");
    let (place, on) = (d.join("chat/providers.json"), d.join("on.json"));
    egress::set_private(d, true);
    std::fs::rename(&place, &on).unwrap();
    let npm = d.join("test-bin/npm");
    let script = std::fs::read_to_string(&npm).unwrap();
    let switch = format!("cp '{}' '{}'", on.display(), place.display());
    std::fs::write(&npm, format!("{script}\n{switch}\n")).unwrap();
    let refused = render(d, "html").await;
    assert!(refused.text.contains("[privado-blocked:program-download]"));
    let started = downloads(d);
    assert!(
        started.len() == 1 && started[0].starts_with("npm "),
        "{started:?}"
    );
}

/// A download that fails is said, leaves nothing half made, and the next call starts again.
#[cfg(unix)]
#[tokio::test]
async fn a_failed_download_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fake_programs(d, "");
    let npm = d.join("test-bin/npm");
    let working = std::fs::read(&npm).unwrap();
    std::fs::write(&npm, "#!/bin/sh\necho registry unreachable >&2\nexit 1\n").unwrap();
    let failed = render(d, "html").await;
    assert!(failed.is_error && failed.text.contains("registry unreachable"));
    assert_eq!(
        std::fs::read_dir(d.join("cache/renderers"))
            .unwrap()
            .count(),
        0
    );
    std::fs::write(&npm, working).unwrap();
    let out = render(d, "html").await;
    assert!(!out.is_error, "{}", out.text);
}

/// A link left in the workspace by code that ran before leads neither the source, the render nor
/// the video out of it.
#[cfg(unix)]
#[tokio::test]
async fn a_link_in_the_workspace_leads_nowhere() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fake_programs(d, "");
    let outside = d.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    let workspace = crate::chat::sandbox::workspace(d, CHAT).unwrap();
    std::fs::create_dir_all(workspace.join("animations")).unwrap();
    for link in ["animations/test", "videos"] {
        let link = workspace.join(link);
        symlink(&outside, &link).unwrap();
        let refused = render(d, "manim").await;
        assert!(refused.is_error && refused.text.contains("not a folder"));
        std::fs::remove_file(&link).unwrap();
    }
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);

    // A link in place of the source is replaced, not followed.
    let own = outside.join("own.txt");
    std::fs::write(&own, "mine").unwrap();
    std::fs::create_dir_all(folder(d, CHAT)).unwrap();
    symlink(&own, folder(d, CHAT).join("scene.py")).unwrap();
    let out = render(d, "manim").await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(std::fs::read_to_string(&own).unwrap(), "mine");

    // A render that leaves a link for its video gives no video.
    let count = videos(d, CHAT);
    fake_programs(
        d,
        &format!(
            r#"for a in "$@"; do case "$a" in */out.mp4) ln -s "{}" "$a"; exit 0;; esac; done"#,
            own.display()
        ),
    );
    assert!(render(d, "manim").await.is_error);
    assert_eq!(videos(d, CHAT), count);
}

/// The real sandbox: a render sees its folder and the system, and neither the user's files, the
/// rest of the workspace, a server on this computer nor the user's sockets.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_render_reads_only_its_folder_and_cannot_connect() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    if !render::isolated(d) {
        return;
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::fs::write(d.join("private.txt"), "private").unwrap();
    let workspace = crate::chat::sandbox::workspace(d, CHAT).unwrap();
    std::fs::create_dir_all(&workspace).unwrap();
    std::fs::write(workspace.join("other.txt"), "other").unwrap();
    let home = std::env::var("HOME").unwrap();
    let probe = format!(
        r#"
try() {{ if eval "$2" > /dev/null 2>&1; then echo "$1 yes"; else echo "$1 no"; fi; }}
{{
try own-folder "cat asset.txt"
try app-folder "cat '{app}/private.txt'"
try workspace "cat ../../other.txt"
try link "cat link.txt"
try home "ls '{home}'"
try sockets "ls /run/user/*"
try system-write "touch /usr/x"
try connect "bash -c 'exec 3<>/dev/tcp/127.0.0.1/{port}'"
}} > seen.txt
"#,
        app = d.display()
    );
    fake_programs(d, &probe);
    std::fs::create_dir_all(folder(d, CHAT)).unwrap();
    std::fs::write(folder(d, CHAT).join("asset.txt"), "a picture").unwrap();
    std::os::unix::fs::symlink(d.join("private.txt"), folder(d, CHAT).join("link.txt")).unwrap();
    let blocked = "own-folder yes\napp-folder no\nworkspace no\nlink no\nhome no\nsockets no\n\
                   system-write no\nconnect no\n";
    for engine in ["manim", "html"] {
        let out = render(d, engine).await;
        assert!(!out.is_error, "{engine}: {}", out.text);
        let seen = std::fs::read_to_string(folder(d, CHAT).join("seen.txt")).unwrap();
        assert_eq!(seen, blocked, "{engine}");
    }
    // The same probe outside the sandbox finds them: it tests something.
    without_sandbox(d);
    assert!(!render(d, "manim").await.is_error);
    let seen = std::fs::read_to_string(folder(d, CHAT).join("seen.txt")).unwrap();
    for open in ["app-folder yes", "workspace yes", "home yes", "connect yes"] {
        assert!(seen.contains(open), "{open}: {seen}");
    }
}

/// With Node.js, FFmpeg and the network (`CORTEX_TEST_ANIMATION` names a folder for the result):
/// HyperFrames is downloaded into that folder and renders in the sandbox with Privado
/// on. The page also tries what it may not do, and shows how that went.
#[tokio::test]
#[ignore]
async fn hyperframes_renders_a_composition() {
    let Some(results) = std::env::var_os("CORTEX_TEST_ANIMATION").map(PathBuf::from) else {
        return;
    };
    // Kept, so running the test again draws with the copy already here.
    let d = &results.join("app");
    std::fs::create_dir_all(d).unwrap();
    let node = programs::node(d).await.unwrap();
    hyperframes::ensure(d, &node).await.unwrap();
    let source = include_str!("testdata/composition.html");
    let mut kept = Vec::new();
    // The last one as on a computer without a sandbox, where Privado would refuse it.
    for (format, private) in [
        ("webm", true),
        ("gif", true),
        ("mp4", true),
        ("webm", false),
    ] {
        let mut file = crate::chat::providers::load(d);
        file.profiles.private = private;
        crate::chat::providers::save(d, &file).unwrap();
        if !private {
            without_sandbox(d);
        }
        let job = job(
            d,
            &json!({ "engine": "html", "source": source, "name": "test", "format": format }),
        )
        .unwrap();
        let out = make(d, CHAT, &job).await;
        println!("{format}: {}", out.text);
        // An FFmpeg without an H.264 encoder says to use webm.
        if format == "mp4" && out.is_error {
            assert!(out.text.contains("WebM"), "{}", out.text);
            continue;
        }
        assert!(!out.is_error, "{}", out.text);
        let v: Value = serde_json::from_str(&out.text).unwrap();
        assert_eq!(v["isolated"], render::isolated(d));
        let workspace = crate::chat::sandbox::workspace(d, CHAT).unwrap();
        let made = workspace.join(v["file"].as_str().unwrap());
        assert!(std::fs::metadata(&made).unwrap().len() > 1000);
        let kind = if private { "render" } else { "open" };
        let copy = results.join(format!("{kind}.{format}"));
        std::fs::copy(made, &copy).unwrap();
        kept.push(copy);
    }
    assert!(kept.len() >= 3, "{kept:?}");
}

/// With ManimGX installed (`CORTEX_TEST_ANIMATION` as above): a real scene, in the sandbox. The
/// scene fails unless its own check finds no home folder and no network.
#[tokio::test]
#[ignore]
async fn manimgx_renders_a_scene() {
    let Some(results) = std::env::var_os("CORTEX_TEST_ANIMATION").map(PathBuf::from) else {
        return;
    };
    let dir = egress::private_folder(false);
    let d = dir.path();
    assert!(d.join("chat/providers.json").is_file());
    let source = include_str!("testdata/scene.py")
        .replace("{home}", &std::env::var("HOME").unwrap())
        .replace("{app}", &d.display().to_string());
    let args = json!({ "engine": "manim", "source": source, "name": "test" });
    let out = make(d, CHAT, &job(d, &args).unwrap()).await;
    println!("{}", out.text);
    assert!(!out.is_error, "{}", out.text);
    let v: Value = serde_json::from_str(&out.text).unwrap();
    assert_eq!(v["isolated"], true);
    let workspace = crate::chat::sandbox::workspace(d, CHAT).unwrap();
    std::fs::copy(
        workspace.join(v["file"].as_str().unwrap()),
        results.join("scene.mp4"),
    )
    .unwrap();
}
