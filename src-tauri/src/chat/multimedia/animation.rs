//! The `make_animation` tool: animated videos written as code and rendered on this computer, for
//! explainers, infographics, kinetic titles, charts, product films and slides that move.
//!
//! Two engines, each an open-source program Cortex runs (never bundled):
//!
//! - **HyperFrames** (HeyGen, Apache-2.0): the composition is an HTML page animated with the
//!   browser's own Web Animations API or CSS animations, which HyperFrames seeks frame by frame
//!   (no animation library, so nothing proprietary is loaded); it captures the page in headless
//!   Chrome and encodes it with FFmpeg. Needs Node.js 22 or later. HyperFrames and its browser
//!   are downloaded once, on first use ([`hyperframes`]).
//! - **ManimGX** (Academa, MIT; native builds GPL): a Python scene in the Manim Community API, for
//!   maths, diagrams and 3D; `manimgx render` draws it with a graphics driver of its own. Needs
//!   `manimgx` (`uv tool install manimgx`).
//!
//! The source is code a model wrote, so a render is protected as `run_code` is: the same gate
//! says whether it runs, asks or is refused (`turn/engine/runner/code.rs`), and it runs in the
//! sandbox where there is one (`sandbox::render`), with no network and none of the user's files
//! but the animation's own folder. Without a sandbox it runs only when the user allows that very
//! render, and never with Privado on, as nothing would keep it off the network.
//!
//! The source is kept in the chat's workspace (`animations/<name>/`), so a later call can change
//! it; the video goes to `videos/`, where the chat plays it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};

use crate::chat::egress;
use crate::chat::error::ChatError;
use crate::chat::sandbox::render::{self, Render};
use cortex_kernel::tool::{ChatTool, Outcome};

mod hyperframes;
mod programs;
#[cfg(test)]
pub(crate) mod testing;

pub const MAKE_ANIMATION: &str = "make_animation";
/// The longest a render may take.
const RENDER_LIMIT: Duration = Duration::from_secs(20 * 60);

/// Which engines can run here.
pub(in crate::chat::multimedia) fn engines() -> Vec<&'static str> {
    let mut out = Vec::new();
    if programs::locate_on_path("node").is_some() {
        out.push("html");
    }
    if programs::locate_on_path("manimgx").is_some() {
        out.push("manim");
    }
    out
}

pub(crate) fn definition() -> ChatTool {
    let available = engines();
    let note = if available.is_empty() {
        " Neither engine is installed yet: HyperFrames needs Node.js 22+, ManimGX needs `uv tool install manimgx`; the call says what to install.".to_string()
    } else {
        format!(
            " Installed: {}.",
            available
                .iter()
                .map(|e| if *e == "html" {
                    "html (HyperFrames)"
                } else {
                    "manim (ManimGX)"
                })
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    ChatTool {
        name: MAKE_ANIMATION.into(),
        description: format!(
            "Make an animated video from code: explainers, infographics, kinetic titles, animated \
             charts, product films, slides that move. The video is shown in the chat and saved in \
             the workspace.\n\n\
             engine \"html\" (HyperFrames): `source` is one HTML page, 1920×1080 unless asked. \
             Rules: the root element has id=\"root\", data-composition-id=\"main\", data-start=\"0\", \
             data-duration=\"<seconds>\", data-width, data-height and data-no-timeline; each element \
             that appears and disappears has class=\"clip\" with data-start, data-duration and \
             data-track-index. Animate with the Web Animations API, no library: in a script that runs \
             as the page loads, `el.animate(keyframes, {{ duration, delay, fill: \"both\", easing \
             }}).pause()`, with times in milliseconds and `delay` the absolute start (paused, so the \
             renderer moves each one frame by frame); CSS @keyframes animations work too. No timers \
             or requestAnimationFrame loops, no video autoplay, no Math.random or Date-based motion \
             (renders must be repeatable). Inline SVG and CSS work. The page has no network: nothing \
             loads from a web address. Fonts: Inter, Montserrat, Outfit, Nunito, Oswald, Roboto, Open \
             Sans, Lato, Poppins, Playfair Display, EB Garamond, JetBrains Mono, IBM Plex Mono, Space \
             Mono, Source Code Pro and Noto Sans JP come built in by name, and so do the system's; any \
             other font, picture or sound must be a data: address or a file in \
             animations/<name>/ of the workspace (put it there first, for example with run_code).\n\n\
             engine \"manim\" (ManimGX): `source` is a Python file `import manimgx as m` with one \
             `class Main(m.Scene)` (or m.ThreeDScene) whose `construct` uses self.play / self.wait; \
             keep content within x∈[-7,7], y∈[-4,4]. Best for maths, diagrams and 3D. The scene has no \
             network and sees only the files in animations/<name>/.\n\n\
             To change an earlier animation, pass its `name` with the whole new source. Rendering \
             takes a minute or more.{note}"
        ),
        parameters: json!({
            "type": "object",
            "properties": {
                "engine": { "type": "string", "enum": ["html", "manim"] },
                "source": { "type": "string", "description": "The whole composition (HTML) or scene (Python)." },
                "name": { "type": "string", "description": "A short name, letters, digits and dashes; reuse it to change an animation." },
                "format": { "type": "string", "enum": ["mp4", "webm", "gif"], "default": "mp4", "description": "webm and gif: html only. Use webm where the computer cannot encode mp4." }
            },
            "required": ["engine", "source"]
        }),
        connector_id: None,
        tool_name: MAKE_ANIMATION.into(),
        read_only: false,
    }
}

/// A safe folder name from the model's.
pub(in crate::chat::multimedia) fn slug(name: &str) -> String {
    let s = crate::support::names::slug(name, 48);
    if s.is_empty() {
        format!("animation-{}", chrono::Local::now().format("%Y%m%d-%H%M%S"))
    } else {
        s
    }
}

/// Checks an HTML composition for what HyperFrames needs, so a mistake is told back to the model
/// before minutes of rendering.
pub(in crate::chat::multimedia) fn check_html(source: &str) -> Result<(), ChatError> {
    let lower = source.to_lowercase();
    if !lower.contains("data-composition-id") {
        return Err(ChatError::Invalid(
            "The root element needs data-composition-id=\"main\".".into(),
        ));
    }
    if !lower.contains("data-duration") {
        return Err(ChatError::Invalid(
            "The root element needs data-duration (seconds).".into(),
        ));
    }
    // Without a registered timeline, HyperFrames waits 45 seconds for one unless told not to.
    if !lower.contains("data-no-timeline") && !source.contains("__timelines") {
        return Err(ChatError::Invalid(
            "Mark the root element with data-no-timeline (the page animates with the Web Animations API or CSS).".into(),
        ));
    }
    Ok(())
}

/// One animation to make: the arguments, checked before the user is asked about it.
#[derive(Debug)]
pub(crate) struct Job {
    engine: Engine,
    source: String,
    name: String,
    format: &'static str,
    /// Whether the render runs in the sandbox: what the user was asked about, so it is decided
    /// once.
    pub(crate) isolated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Engine {
    Html,
    Manim,
}

impl Engine {
    fn name(self) -> &'static str {
        match self {
            Engine::Html => "html",
            Engine::Manim => "manim",
        }
    }

    fn file(self) -> &'static str {
        match self {
            Engine::Html => "index.html",
            Engine::Manim => "scene.py",
        }
    }
}

/// Checks a call: its source, and that Privado lets it go ahead. Starts and writes nothing.
pub(crate) fn job(config_dir: &Path, args: &Value) -> Result<Job, ChatError> {
    let s = |k: &str| {
        args.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default()
    };
    let source = args
        .get("source")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if source.trim().is_empty() {
        return Err(ChatError::Invalid(
            "Give the whole composition or scene as `source`.".into(),
        ));
    }
    let engine = match s("engine") {
        "html" => {
            check_html(source)?;
            Engine::Html
        }
        "manim" => {
            if !source.contains("class Main") {
                return Err(ChatError::Invalid(
                    "Name the scene class Main (class Main(m.Scene)).".into(),
                ));
            }
            Engine::Manim
        }
        other => {
            return Err(ChatError::Invalid(format!(
                "Unknown engine `{other}`: use html or manim."
            )))
        }
    };
    let format = match (engine, s("format")) {
        (Engine::Html, "gif") => "gif",
        (Engine::Html, "webm") => "webm",
        _ => "mp4",
    };
    let job = Job {
        engine,
        source: source.to_string(),
        name: slug(s("name")),
        format,
        isolated: render::isolated(config_dir),
    };
    privado_allows(config_dir, &job)?;
    Ok(job)
}

/// With Privado on, a render must be one the sandbox keeps off the network, by a renderer that is
/// already here.
fn privado_allows(config_dir: &Path, job: &Job) -> Result<(), ChatError> {
    if !job.isolated && egress::private_in(config_dir) {
        return Err(ChatError::Invalid(
            "With Private on, animations are only rendered in the sandbox, which keeps them off \
             the network, and this computer has no sandbox (bubblewrap on Linux). Nothing ran. \
             Tell the user; do not retry."
                .into(),
        ));
    }
    if job.engine == Engine::Html && hyperframes::installed(config_dir).is_none() {
        hyperframes::may_fetch(config_dir)?;
    }
    Ok(())
}

pub(crate) async fn make(config_dir: &Path, conversation_id: &str, job: &Job) -> Outcome {
    match run(config_dir, conversation_id, job).await {
        Ok(text) => Outcome {
            text,
            is_error: false,
        },
        Err(e) => Outcome::err(e),
    }
}

async fn run(config_dir: &Path, conversation_id: &str, job: &Job) -> Result<String, ChatError> {
    // Privado can have been turned on while the user was being asked.
    privado_allows(config_dir, job)?;
    let workspace = crate::chat::sandbox::workspace(config_dir, conversation_id)?;
    let folder = own_folder(&workspace, &["animations", &job.name])?;
    let videos = own_folder(&workspace, &["videos"])?;
    write_own(&folder, job.engine.file(), &job.source)?;
    // A project file, so the folder also opens in HyperFrames' own tools.
    if job.engine == Engine::Html && !folder.join("hyperframes.json").exists() {
        write_own(
            &folder,
            "hyperframes.json",
            &json!({ "name": job.name }).to_string(),
        )?;
    }
    let cache = config_dir.join("cache").join("renderers");
    std::fs::create_dir_all(&cache).map_err(ChatError::internal)?;
    let scratch = tempfile::Builder::new()
        .prefix(".render-")
        .tempdir_in(cache.canonicalize().map_err(ChatError::internal)?)
        .map_err(ChatError::internal)?;
    let drawn = scratch.path().join(format!("out.{}", job.format));
    let command = command(config_dir, job, &folder, scratch.path()).await?;
    let started = std::time::Instant::now();
    let output = finish(command).await?;
    // Only a file the render itself wrote: a link could name any file of the user's.
    let whole = std::fs::symlink_metadata(&drawn).is_ok_and(|m| m.is_file() && m.len() > 0);
    if !output.status.success() || !whole {
        let log = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return Err(ChatError::Invalid(format!(
            "The render failed. Fix the source and try again.\n{}",
            last_lines(&log, 15)
        )));
    }
    let file = format!(
        "{}-{}.{}",
        job.name,
        chrono::Local::now().format("%H%M%S"),
        job.format
    );
    std::fs::rename(&drawn, videos.join(&file)).map_err(ChatError::internal)?;
    Ok(json!({
        "file": format!("videos/{file}"),
        "source": format!("animations/{}/{}", job.name, job.engine.file()),
        "name": job.name,
        "engine": job.engine.name(),
        "isolated": job.isolated,
        "seconds_to_render": started.elapsed().as_secs(),
    })
    .to_string())
}

/// The command that draws `folder` into `out.<format>` of `scratch`, the renderer downloaded
/// first when it is not here yet.
async fn command(
    config_dir: &Path,
    job: &Job,
    folder: &Path,
    scratch: &Path,
) -> Result<tokio::process::Command, ChatError> {
    let seen = render::scratch_seen(job.isolated, scratch);
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let out = text(&seen.join(format!("out.{}", job.format)));
    let mut vars: Vec<(String, String)> = [
        ("HOME", text(&seen)),
        ("TMPDIR", text(&seen)),
        ("LANG", "C.UTF-8".to_string()),
        ("NO_COLOR", "1".to_string()),
        ("PYTHONDONTWRITEBYTECODE", "1".to_string()),
        (
            "PATH",
            if job.isolated {
                "/usr/local/bin:/usr/bin:/bin".to_string()
            } else {
                std::env::var("PATH").unwrap_or_default()
            },
        ),
    ]
    .map(|(k, v)| (k.to_string(), v))
    .into();
    let (program, args, shown) = match job.engine {
        Engine::Html => {
            let node = programs::node(config_dir).await?;
            let renderer = hyperframes::ensure(config_dir, &node).await?;
            let mut shown = vec![renderer.folder];
            shown.extend(programs::single(&node));
            vars.extend(hyperframes::QUIET.map(|(k, v)| (k.to_string(), v.to_string())));
            vars.push(("HYPERFRAMES_BROWSER_PATH".into(), text(&renderer.browser)));
            // Where the sandbox does not hold it, the page at least reaches no private address.
            vars.push(("PRODUCER_RESTRICT_PAGE_NETWORK".into(), "1".into()));
            for (name, var) in [
                ("ffmpeg", "HYPERFRAMES_FFMPEG_PATH"),
                ("ffprobe", "HYPERFRAMES_FFPROBE_PATH"),
            ] {
                let found = programs::locate(config_dir, name).and_then(|p| p.canonicalize().ok());
                if let Some(path) = found {
                    vars.push((var.into(), text(&path)));
                    shown.extend(programs::single(&path));
                }
            }
            let args = [
                &text(&renderer.script),
                "render",
                ".",
                "-o",
                &out,
                "--format",
                job.format,
                "--quality",
                "looks",
                "--quiet",
                // Files the page names outside its folder are left out, sandbox or not.
                "--refuse-outside-files",
            ]
            .map(str::to_string)
            .to_vec();
            (node, args, shown)
        }
        Engine::Manim => {
            let (program, shown) = programs::manimgx(config_dir)?;
            let args = ["render", "scene.py", "Main", "-o", &out].map(str::to_string);
            (program, args.to_vec(), shown)
        }
    };
    render::command(
        job.isolated,
        &Render {
            folder,
            scratch,
            program: &program,
            args: &args,
            programs: &shown,
            vars: &vars,
        },
    )
}

async fn finish(mut command: tokio::process::Command) -> Result<std::process::Output, ChatError> {
    tokio::time::timeout(RENDER_LIMIT, command.output())
        .await
        .map_err(|_| {
            ChatError::Invalid(
                "The render took longer than 20 minutes and was stopped; make it shorter or simpler."
                    .into(),
            )
        })?
        .map_err(|e| ChatError::Invalid(format!("The renderer could not start: {e}")))
}

/// The folder at `parts` inside the workspace, made when missing. Code the model ran before can
/// have left a link there, which would lead the render out of the workspace: refused.
fn own_folder(workspace: &Path, parts: &[&str]) -> Result<PathBuf, ChatError> {
    std::fs::create_dir_all(workspace).map_err(ChatError::internal)?;
    let mut folder = workspace.canonicalize().map_err(ChatError::internal)?;
    for part in parts {
        folder.push(part);
        match std::fs::symlink_metadata(&folder) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => {
                return Err(ChatError::Invalid(format!(
                    "`{}` in the workspace is not a folder; remove it or use another name.",
                    parts.join("/")
                )))
            }
            Err(_) => std::fs::create_dir(&folder).map_err(ChatError::internal)?,
        }
    }
    Ok(folder)
}

/// Writes `folder/name` whole, in place of whatever is there: never through a link.
fn write_own(folder: &Path, name: &str, text: &str) -> Result<(), ChatError> {
    use std::io::Write;
    let mut file = tempfile::NamedTempFile::new_in(folder).map_err(ChatError::internal)?;
    file.write_all(text.as_bytes())
        .map_err(ChatError::internal)?;
    file.persist(folder.join(name))
        .map_err(|e| ChatError::internal(e.error))?;
    Ok(())
}

/// The end of a program's output, without HyperFrames' progress lines.
fn last_lines(log: &str, count: usize) -> String {
    let lines: Vec<&str> = log
        .lines()
        .filter(|l| !l.starts_with("@hf-") && !l.trim().is_empty())
        .collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

#[cfg(test)]
mod tests;
