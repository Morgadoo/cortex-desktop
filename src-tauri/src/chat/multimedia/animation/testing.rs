//! Stand-ins for the programs of a render, so the tests need neither Node.js nor ManimGX: they
//! note that they started, run what the test gives them, and write the video asked for.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

/// Puts the stand-ins in `config_dir`, in place of this computer's programs. A render runs the
/// shell script `inside` in the animation's folder before it writes its video.
pub(crate) fn fake_programs(config_dir: &Path, inside: &str) {
    let bin = config_dir.join("test-bin");
    std::fs::create_dir_all(&bin).unwrap();
    let log = started_log(config_dir);
    let log = log.display();
    let render = format!(
        r#"echo "$*" > ran.txt
env | cut -d= -f1 | sort > env.txt
{inside}
while [ $# -gt 0 ]; do [ "$1" = -o ] && out=$2; shift; done
echo video > "$out"
"#
    );
    // The render cannot reach the log (it is outside its folder), only its own folder.
    program(
        &bin.join("node"),
        &format!(
            r#"if [ "$1" = -p ]; then echo "$0"; exit; fi
if [ "$2" = browser ]; then
  echo "browser $(env | grep -c SECRET)" >> "{log}"
  mkdir -p "$HYPERFRAMES_CACHE_DIR/chrome/build"
  echo browser > "$HYPERFRAMES_CACHE_DIR/chrome/build/chrome-headless-shell"
  exit
fi
{render}"#
        ),
    );
    program(
        &bin.join("npm"),
        &format!(
            r#"echo "npm $*" >> "{log}"
mkdir -p node_modules/hyperframes/bin
echo script > node_modules/hyperframes/bin/hyperframes.mjs
"#
        ),
    );
    program(&bin.join("manimgx"), &render);
}

fn program(path: &Path, script: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{script}")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn started_log(config_dir: &Path) -> PathBuf {
    config_dir.join("started.txt")
}

/// The programs of a download that started, one a line.
pub(crate) fn downloads(config_dir: &Path) -> Vec<String> {
    std::fs::read_to_string(started_log(config_dir))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

/// A call for each engine, for an animation called `test`.
pub(crate) fn call(engine: &str) -> Value {
    let source = match engine {
        "html" => {
            r#"<div id="root" data-composition-id="main" data-duration="1" data-no-timeline></div>"#
        }
        _ => "import manimgx as m\nclass Main(m.Scene):\n    pass\n",
    };
    json!({ "engine": engine, "source": source, "name": "test" })
}

/// The animation's folder in the workspace of `conversation`.
pub(crate) fn folder(config_dir: &Path, conversation: &str) -> PathBuf {
    crate::chat::sandbox::workspace(config_dir, conversation)
        .unwrap()
        .join("animations/test")
}

/// The videos in the workspace of `conversation`.
pub(crate) fn videos(config_dir: &Path, conversation: &str) -> usize {
    let workspace = crate::chat::sandbox::workspace(config_dir, conversation).unwrap();
    std::fs::read_dir(workspace.join("videos")).map_or(0, Iterator::count)
}

/// Makes the renders of `config_dir` unsandboxed, as on a computer without bubblewrap.
pub(crate) fn without_sandbox(config_dir: &Path) {
    crate::chat::sandbox::unsandboxed_for_test()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .push(config_dir.to_path_buf());
}
