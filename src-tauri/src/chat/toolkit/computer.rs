//! Computer use: the assistant sees the screen and uses the mouse and keyboard, as OpenBot and
//! Anthropic's computer-use tool allow.
//!
//! Off by default (Settings → Privacy & permissions). Screenshots are reads; every other action goes
//! through the same approval gate as any connector tool, so in Ask mode each click asks, and in
//! Auto each one is checked against the request. After an action the screen is captured again,
//! so the model sees what happened. Screenshots go to the model scaled to at most
//! [`MAX_WIDTH`] pixels wide as JPEG; coordinates it sends back are in that scaled space.
//!
//! Uses the platform's own tools: on Linux `xdotool` with ImageMagick `import` (X11), or `grim`
//! with `ydotool` (and `wtype` for typing when ydotool is missing) on Wayland; on macOS
//! `screencapture` and `cliclick`. When one is missing the tool says what to install.
//!
//! The screen is reached through [`Screen`]: [`HostScreen`], the user's own, or an agent's
//! machine (`machines::screen`, R6.4), chosen by the call's [`Target`]. Everything above it (the
//! per-app rules, the scaling of coordinates, the screenshot after each action) is the same.

use crate::chat::error::ChatError;
use crate::support::settings_file::SettingsFile;
use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::Mutex;

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::process::Command;

use cortex_kernel::tool::ChatTool;

pub const CONNECTOR: &str = "computer";
pub const TOOL: &str = "computer";
/// Screenshots wider than this are scaled down for the model.
pub const MAX_WIDTH: u32 = 1280;
/// How calls on an agent's machine meet the registry's gate: a connector of their own, whose
/// screen counts as web content (`cortex_tools::exposure`), and whose "Always allow" is not the
/// person's screen's.
pub(crate) const MACHINE_GATE: &str = "machine";

/// Whose screen a call reaches (report 07 §6.1): the person's own, or the agent's machine. An
/// agent with a machine only ever gets [`Target::Machine`]; nothing turns it back into `Host`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum Target {
    #[default]
    Host,
    Machine {
        agent: String,
    },
}

impl Target {
    /// The target of an agent's calls: its machine when it has one (`machine` set).
    pub(crate) fn of_agent(agent: Option<(&str, bool)>) -> Self {
        match agent {
            Some((id, true)) => Target::Machine { agent: id.into() },
            _ => Target::Host,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct ComputerSettings {
    pub enabled: bool,
    /// Windows the assistant may never act in: words matched in the front window's title or app
    /// name, case-insensitively (a bank, a password manager).
    pub blocked_apps: Vec<String>,
    /// When set, the only windows it may act in.
    pub only_apps: Vec<String>,
    /// Seconds an irreversible action on an agent's machine waits, with "Cancel" (R6.6): 3 to 5,
    /// 4 when unset (`cortex_machines::policy::review_pause`).
    pub review_pause: Option<u8>,
}

/// Whether an action may run with `window` in front, under the per-app rules. An empty title is one
/// that is not known (`xdotool` gives none for a window of Wayland's own), and no rule can be held
/// against it.
pub(in crate::chat::toolkit) fn app_allowed(
    settings: &ComputerSettings,
    window: &str,
) -> Result<(), ChatError> {
    let mut rules = settings.blocked_apps.iter().chain(&settings.only_apps);
    if window.trim().is_empty() && rules.any(|r| !r.trim().is_empty()) {
        return Err(ChatError::Invalid("Nothing was done: the title of the window in front is not known (usual on Linux with Wayland, or when every window is minimised), so the user's rules on which apps you may act in cannot be checked. Tell the user, and ask them to do this step, or to remove the rules in Settings → Privacy & permissions → Computer use if you may act in any app.".into()));
    }
    let w = window.to_lowercase();
    let has = |rule: &String| !rule.trim().is_empty() && w.contains(&rule.trim().to_lowercase());
    if let Some(rule) = settings.blocked_apps.iter().find(|r| has(r)) {
        return Err(ChatError::Invalid(format!("Computer use is not allowed in “{window}” (it matches “{}” in Settings → Privacy & permissions → Computer use). Ask the user to do this step.", rule.trim())));
    }
    let only: Vec<&String> = settings
        .only_apps
        .iter()
        .filter(|r| !r.trim().is_empty())
        .collect();
    if !only.is_empty() && !only.iter().any(|r| has(r)) {
        return Err(ChatError::Invalid(format!("Computer use is only allowed in {} (Settings → Privacy & permissions → Computer use), and “{window}” is in front. Ask the user to bring the right window forward.", only.iter().map(|r| format!("“{}”", r.trim())).collect::<Vec<_>>().join(", "))));
    }
    Ok(())
}

const COMPUTER_FILE: SettingsFile<ComputerSettings> = SettingsFile::sealed("chat/computer.json");

pub(crate) fn load(config_dir: &Path) -> ComputerSettings {
    COMPUTER_FILE.load(config_dir)
}

pub(crate) fn save(config_dir: &Path, settings: &ComputerSettings) -> Result<(), ChatError> {
    COMPUTER_FILE
        .save(config_dir, settings)
        .map_err(String::from)
        .map_err(ChatError::Invalid)
}

pub(crate) fn definition() -> ChatTool {
    ChatTool {
        name: TOOL.into(),
        description:
            "See and use this computer's screen, mouse and keyboard. Start with a screenshot; \
            coordinates are pixels in the latest screenshot. After each action a new screenshot \
            comes back. Prefer keyboard shortcuts when they are reliable. Use it only for what \
            the user asked; other tools are better for files, commands and the web."
                .into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ["screenshot", "click", "double_click", "right_click", "move", "type", "key", "scroll"] },
                "x": { "type": "integer", "description": "For click, double_click, right_click, move and scroll." },
                "y": { "type": "integer" },
                "text": { "type": "string", "description": "For type: the text to type." },
                "keys": { "type": "string", "description": "For key: a combination like ctrl+s, Return or alt+Tab." },
                "direction": { "type": "string", "enum": ["up", "down"], "description": "For scroll." },
                "amount": { "type": "integer", "minimum": 1, "maximum": 20, "description": "For scroll: how many steps." }
            },
            "required": ["action"]
        }),
        connector_id: Some(CONNECTOR.into()),
        tool_name: TOOL.into(),
        read_only: false,
    }
}

/// Per conversation: the latest screenshot (JPEG, base64) waiting to go to the model, and the
/// factor from screenshot pixels to screen pixels. Kept in the app's state:
/// `state.part::<Screens>()`.
#[derive(Default)]
pub struct Screens {
    shots: Mutex<HashMap<String, String>>,
    scales: Mutex<HashMap<String, f64>>,
}

/// The screenshot the last call took, for the tool result; taken once.
pub(in crate::chat) fn take_image(screens: &Screens, conversation_id: &str) -> Option<String> {
    screens.shots.lock().ok()?.remove(conversation_id)
}

async fn output(program: &str, args: &[&str]) -> Result<Vec<u8>, ChatError> {
    let out = Command::new(program)
        .args(args)
        .output()
        .await
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                format!("`{program}` is not installed. {}", install_hint())
            }
            _ => format!("{program}: {e}"),
        })
        .map_err(ChatError::Invalid)?;
    if !out.status.success() {
        return Err(ChatError::Invalid(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(out.stdout)
}

fn install_hint() -> &'static str {
    if cfg!(target_os = "macos") {
        "Computer use on macOS needs cliclick (brew install cliclick) and screen-recording and accessibility permission for this app."
    } else if cfg!(target_os = "linux") {
        "Computer use on Linux needs xdotool and ImageMagick on X11; on Wayland, grim for screenshots and ydotool (with ydotoold running) for the mouse and keys, or wtype for typing."
    } else {
        "Computer use is available on Linux and macOS."
    }
}

/// A Wayland session without X11 (where xdotool cannot reach other windows).
fn wayland() -> bool {
    cfg!(target_os = "linux")
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var_os("DISPLAY").is_none()
}

/// Linux input event codes (`linux/input-event-codes.h`) for the keys a model names, for ydotool.
fn key_code(name: &str) -> Option<u16> {
    let n = name.trim().to_lowercase();
    const LETTERS: [u16; 26] = [
        30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17,
        45, 21, 44,
    ];
    if n.len() == 1 {
        let c = n.chars().next()?;
        if c.is_ascii_lowercase() {
            return Some(LETTERS[(c as u8 - b'a') as usize]);
        }
        if c.is_ascii_digit() {
            return Some(if c == '0' {
                11
            } else {
                u16::from(c as u8 - b'0') + 1
            });
        }
    }
    if let Some(f) = n.strip_prefix('f').and_then(|d| d.parse::<u16>().ok()) {
        return match f {
            1..=10 => Some(58 + f),
            11 => Some(87),
            12 => Some(88),
            _ => None,
        };
    }
    Some(match n.as_str() {
        "ctrl" | "control" | "control_l" => 29,
        "shift" | "shift_l" => 42,
        "alt" | "alt_l" | "option" => 56,
        "super" | "super_l" | "meta" | "cmd" | "win" => 125,
        "return" | "enter" => 28,
        "escape" | "esc" => 1,
        "tab" => 15,
        "backspace" => 14,
        "space" => 57,
        "delete" | "del" => 111,
        "home" => 102,
        "end" => 107,
        "page_up" | "pageup" | "prior" => 104,
        "page_down" | "pagedown" | "next" => 109,
        "up" => 103,
        "down" => 108,
        "left" => 105,
        "right" => 106,
        "minus" | "-" => 12,
        "equal" | "=" => 13,
        "comma" | "," => 51,
        "period" | "." => 52,
        "slash" | "/" => 53,
        _ => return None,
    })
}

/// ydotool's `key` arguments for a chord like `ctrl+shift+t`: every key down in order, then up in reverse.
fn ydotool_keys(keys: &str) -> Result<Vec<String>, ChatError> {
    let codes = keys
        .split('+')
        .map(|k| {
            key_code(k).ok_or_else(|| {
                format!(
                    "The key {} is not known; use names like ctrl, shift, Return, Tab, a, F5.",
                    k.trim()
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(ChatError::Invalid)?;
    let mut out: Vec<String> = codes.iter().map(|c| format!("{c}:1")).collect();
    out.extend(codes.iter().rev().map(|c| format!("{c}:0")));
    Ok(out)
}

/// wtype's arguments for a chord: modifiers held with -M, the key with -k, released with -m.
fn wtype_keys(keys: &str) -> Vec<String> {
    let parts: Vec<&str> = keys
        .split('+')
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .collect();
    let Some((key, mods)) = parts.split_last() else {
        return Vec::new();
    };
    let modifier = |m: &str| match m.to_lowercase().as_str() {
        "control" | "control_l" => "ctrl".to_string(),
        "super_l" | "meta" | "cmd" | "win" => "logo".to_string(),
        "super" => "logo".to_string(),
        other => other.to_string(),
    };
    let mut out = Vec::new();
    for m in mods {
        out.extend(["-M".to_string(), modifier(m)]);
    }
    out.extend(["-k".to_string(), (*key).to_string()]);
    for m in mods.iter().rev() {
        out.extend(["-m".to_string(), modifier(m)]);
    }
    out
}

/// The commands for one action on Wayland: ydotool for the pointer and keys.
fn wayland_plan(
    action: &str,
    at: Option<(i64, i64)>,
    input: &Value,
) -> Result<Vec<Vec<String>>, ChatError> {
    let owned = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect::<Vec<String>>();
    let mut plan = Vec::new();
    if let Some((x, y)) = at {
        plan.push(owned(&[
            "ydotool",
            "mousemove",
            "--absolute",
            "-x",
            &x.to_string(),
            "-y",
            &y.to_string(),
        ]));
    }
    match action {
        "click" => plan.push(owned(&["ydotool", "click", "0xC0"])),
        "double_click" => plan.push(owned(&["ydotool", "click", "--repeat", "2", "0xC0"])),
        "right_click" => plan.push(owned(&["ydotool", "click", "0xC1"])),
        "move" => {}
        "type" => plan.push(owned(&[
            "ydotool",
            "type",
            "--",
            input
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        ])),
        "key" => {
            let mut cmd = owned(&["ydotool", "key"]);
            cmd.extend(ydotool_keys(
                input
                    .get("keys")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            )?);
            plan.push(cmd);
        }
        "scroll" => {
            let amount = input
                .get("amount")
                .and_then(Value::as_i64)
                .unwrap_or(3)
                .clamp(1, 20);
            let down = input.get("direction").and_then(Value::as_str) != Some("up");
            plan.push(owned(&[
                "ydotool",
                "mousemove",
                "--wheel",
                "-x",
                "0",
                "-y",
                &(if down { -amount } else { amount }).to_string(),
            ]));
        }
        other => return Err(ChatError::Invalid(format!("Unknown action {other}."))),
    }
    Ok(plan)
}

/// Runs a Wayland action; typing and keys fall back to wtype when ydotool is missing.
async fn wayland_act(action: &str, at: Option<(i64, i64)>, input: &Value) -> Result<(), ChatError> {
    for cmd in wayland_plan(action, at, input)? {
        let args: Vec<&str> = cmd[1..].iter().map(String::as_str).collect();
        match output(&cmd[0], &args).await {
            Ok(_) => {}
            Err(e)
                if e.to_string().contains("is not installed")
                    && matches!(action, "type" | "key")
                    && at.is_none() =>
            {
                let wtype: Vec<String> = if action == "type" {
                    vec![
                        "--".into(),
                        input
                            .get("text")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                    ]
                } else {
                    wtype_keys(
                        input
                            .get("keys")
                            .and_then(Value::as_str)
                            .unwrap_or_default(),
                    )
                };
                output(
                    "wtype",
                    &wtype.iter().map(String::as_str).collect::<Vec<_>>(),
                )
                .await?;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// The screen as PNG bytes.
pub(crate) async fn capture() -> Result<Vec<u8>, ChatError> {
    if cfg!(target_os = "macos") {
        let path = std::env::temp_dir().join(format!(
            "cortex-screen-{}.png",
            uuid::Uuid::new_v4().simple()
        ));
        let p = path.to_string_lossy().into_owned();
        output("screencapture", &["-x", "-t", "png", &p]).await?;
        let bytes = crate::chat::at_rest::read(&path).map_err(ChatError::internal);
        let _ = std::fs::remove_file(&path);
        return bytes;
    }
    if cfg!(target_os = "linux") {
        if wayland() {
            return output("grim", &["-t", "png", "-"]).await;
        }
        return output("import", &["-window", "root", "png:-"]).await;
    }
    Err(ChatError::Invalid(install_hint().into()))
}

/// Scales a PNG to at most `max_width` wide as JPEG; returns base64 and the scale back to screen.
pub(in crate::chat) fn shrink(
    png: &[u8],
    max_width: u32,
) -> Result<(String, f64, u32, u32), ChatError> {
    let image = image::load_from_memory(png)
        .map_err(|e| ChatError::Invalid(format!("The screenshot could not be read: {e}")))?;
    let (w, h) = (image.width(), image.height());
    let scale = if w > max_width {
        f64::from(w) / f64::from(max_width)
    } else {
        1.0
    };
    let small = if scale > 1.0 {
        image.resize(
            max_width,
            (f64::from(h) / scale).round() as u32,
            image::imageops::FilterType::Triangle,
        )
    } else {
        image
    };
    let mut jpeg = Vec::new();
    small
        .to_rgb8()
        .write_to(&mut Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
        .map_err(ChatError::internal)?;
    Ok((
        base64::engine::general_purpose::STANDARD.encode(jpeg),
        scale,
        small.width(),
        small.height(),
    ))
}

/// A screen the assistant sees and acts on.
#[async_trait::async_trait]
pub(crate) trait Screen: Send + Sync {
    /// The screen as PNG bytes.
    async fn capture(&self) -> Result<Vec<u8>, ChatError>;
    /// One action other than a screenshot. `at` is the point in screen pixels, already mapped
    /// from the screenshot, for the actions that take one.
    async fn act(
        &self,
        action: &str,
        at: Option<(i64, i64)>,
        input: &Value,
    ) -> Result<String, ChatError>;
    /// The title of the window in front, for the per-app rules.
    async fn active_window(&self) -> String;
    /// Whether it is certain that no window is open, so that there is no app to act in.
    async fn nothing_open(&self) -> bool {
        false
    }
}

/// The user's own screen, through the platform's tools.
pub(crate) struct HostScreen;

#[async_trait::async_trait]
impl Screen for HostScreen {
    async fn capture(&self) -> Result<Vec<u8>, ChatError> {
        capture().await
    }

    async fn act(
        &self,
        action: &str,
        at: Option<(i64, i64)>,
        input: &Value,
    ) -> Result<String, ChatError> {
        act(action, at, input).await
    }

    async fn active_window(&self) -> String {
        tokio::task::spawn_blocking(crate::chat::recorder::active_window)
            .await
            .unwrap_or_default()
    }
}

async fn screenshot(
    screen: &dyn Screen,
    screens: &Screens,
    conversation_id: &str,
) -> Result<String, ChatError> {
    let png = screen.capture().await?;
    let (data, scale, w, h) = shrink(&png, MAX_WIDTH)?;
    if let Ok(mut s) = screens.shots.lock() {
        s.insert(conversation_id.to_string(), data);
    }
    if let Ok(mut s) = screens.scales.lock() {
        s.insert(conversation_id.to_string(), scale);
    }
    Ok(format!(
        "Screenshot attached ({w}×{h}). Coordinates are in this image's pixels."
    ))
}

/// Screen coordinates for a point in the latest screenshot.
fn point(screens: &Screens, conversation_id: &str, input: &Value) -> Result<(i64, i64), ChatError> {
    let x = input
        .get("x")
        .and_then(Value::as_i64)
        .ok_or_else(|| ChatError::Invalid("Give x and y from the latest screenshot.".into()))?;
    let y = input
        .get("y")
        .and_then(Value::as_i64)
        .ok_or_else(|| ChatError::Invalid("Give x and y from the latest screenshot.".into()))?;
    let scale = screens
        .scales
        .lock()
        .ok()
        .and_then(|s| s.get(conversation_id).copied())
        .unwrap_or(1.0);
    Ok((
        (x as f64 * scale).round() as i64,
        (y as f64 * scale).round() as i64,
    ))
}

/// Where an action will land on the screen, for the ones that take a point (R6.6 marks it).
pub(in crate::chat::toolkit) fn target(
    screens: &Screens,
    conversation_id: &str,
    input: &Value,
) -> Result<Option<(i64, i64)>, ChatError> {
    let action = input.get("action").and_then(Value::as_str).unwrap_or("");
    if takes_point(action, input) {
        point(screens, conversation_id, input).map(Some)
    } else {
        Ok(None)
    }
}

/// Whether an action takes a point: the clicks and moves, and a scroll given one.
fn takes_point(action: &str, input: &Value) -> bool {
    matches!(action, "click" | "double_click" | "right_click" | "move")
        || (action == "scroll" && input.get("x").is_some())
}

/// What an action did, for the model, once it ran.
pub(in crate::chat::toolkit) fn done_text(
    action: &str,
    at: Option<(i64, i64)>,
    input: &Value,
) -> String {
    let text = |k: &str| input.get(k).and_then(Value::as_str).unwrap_or_default();
    match (action, at) {
        ("type", _) => format!("Typed {} characters.", text("text").chars().count()),
        ("key", _) => format!("Pressed {}.", text("keys")),
        ("scroll", _) => format!(
            "Scrolled {} {} steps.",
            if text("direction") == "up" {
                "up"
            } else {
                "down"
            },
            scroll_amount(input)
        ),
        (_, Some((x, y))) => format!("{action} at {x},{y} (screen pixels)."),
        (_, None) => format!("Done: {action}."),
    }
}

fn scroll_amount(input: &Value) -> u64 {
    input
        .get("amount")
        .and_then(Value::as_u64)
        .unwrap_or(3)
        .clamp(1, 20)
}

/// The xdotool argument lists for one action on an X11 screen: the person's own, or an agent's
/// machine (run there through `podman exec`). Text and keys are single arguments after `--`, so
/// nothing the model writes is read as an option.
pub(crate) fn xdotool_plan(
    action: &str,
    at: Option<(i64, i64)>,
    input: &Value,
) -> Result<Vec<Vec<String>>, ChatError> {
    let owned = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect::<Vec<String>>();
    let text = |k: &str| {
        input
            .get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let at_point =
        || at.ok_or_else(|| ChatError::Invalid("Give x and y from the latest screenshot.".into()));
    Ok(match action {
        "click" | "double_click" | "right_click" | "move" => {
            let (x, y) = at_point()?;
            let mut cmd = owned(&["mousemove", "--sync", &x.to_string(), &y.to_string()]);
            match action {
                "click" => cmd.extend(owned(&["click", "1"])),
                "double_click" => cmd.extend(owned(&["click", "--repeat", "2", "1"])),
                "right_click" => cmd.extend(owned(&["click", "3"])),
                _ => {}
            }
            vec![cmd]
        }
        "type" => {
            let t = text("text");
            if t.is_empty() {
                return Err(ChatError::Invalid("Give the text to type.".into()));
            }
            vec![owned(&["type", "--delay", "12", "--", &t])]
        }
        "key" => {
            let keys = text("keys");
            if keys.is_empty() {
                return Err(ChatError::Invalid("Give the keys, like ctrl+s.".into()));
            }
            vec![owned(&["key", "--", &keys])]
        }
        "scroll" => {
            let mut plan = Vec::new();
            if let Some((x, y)) = at {
                plan.push(owned(&[
                    "mousemove",
                    "--sync",
                    &x.to_string(),
                    &y.to_string(),
                ]));
            }
            let button = if text("direction") == "up" { "4" } else { "5" };
            plan.push(owned(&[
                "click",
                "--repeat",
                &scroll_amount(input).to_string(),
                button,
            ]));
            plan
        }
        other => return Err(ChatError::Invalid(format!("Unknown action {other}."))),
    })
}

/// One action on the user's own screen; `at` is set for the actions that take a point.
async fn act(action: &str, at: Option<(i64, i64)>, input: &Value) -> Result<String, ChatError> {
    let text = |k: &str| {
        input
            .get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    if wayland() {
        if action == "type" && text("text").is_empty() {
            return Err(ChatError::Invalid("Give the text to type.".into()));
        }
        if action == "key" && text("keys").is_empty() {
            return Err(ChatError::Invalid("Give the keys, like ctrl+s.".into()));
        }
        wayland_act(action, at, input).await?;
        return Ok(match at {
            Some((x, y)) => format!("{action} at {x},{y} (screen pixels)."),
            None => format!("Done: {action}."),
        });
    }
    if !cfg!(target_os = "macos") {
        for cmd in xdotool_plan(action, at, input)? {
            let args: Vec<&str> = cmd.iter().map(String::as_str).collect();
            output("xdotool", &args).await?;
        }
        return Ok(done_text(action, at, input));
    }
    match action {
        "click" | "double_click" | "right_click" | "move" => {
            let (x, y) = at.ok_or_else(|| {
                ChatError::Invalid("Give x and y from the latest screenshot.".into())
            })?;
            let verb = match action {
                "click" => "c",
                "double_click" => "dc",
                "right_click" => "rc",
                _ => "m",
            };
            output("cliclick", &[&format!("{verb}:{x},{y}")]).await?;
        }
        "type" => {
            let t = text("text");
            if t.is_empty() {
                return Err(ChatError::Invalid("Give the text to type.".into()));
            }
            output("cliclick", &[&format!("t:{t}")]).await?;
        }
        "key" => {
            let keys = text("keys");
            if keys.is_empty() {
                return Err(ChatError::Invalid("Give the keys, like ctrl+s.".into()));
            }
            output("cliclick", &[&format!("kp:{}", keys.to_lowercase())]).await?;
        }
        "scroll" => {
            return Err(ChatError::Invalid(
                "Scrolling is not available on macOS yet; use the arrow or Page keys.".into(),
            ))
        }
        other => return Err(ChatError::Invalid(format!("Unknown action {other}."))),
    }
    Ok(done_text(action, at, input))
}

/// Runs one computer action on the user's screen; every action but a screenshot is followed by
/// a fresh screenshot.
pub async fn run(
    screens: &Screens,
    conversation_id: &str,
    input: &Value,
) -> Result<String, ChatError> {
    run_on(&HostScreen, screens, conversation_id, input).await
}

/// Runs one computer action on `screen`, under the person's rules as they are now.
pub(crate) async fn run_on(
    screen: &dyn Screen,
    screens: &Screens,
    conversation_id: &str,
    input: &Value,
) -> Result<String, ChatError> {
    let rules = crate::reporting::early_config_dir().map_or_else(Default::default, |d| load(&d));
    run_under(&rules, screen, screens, conversation_id, input).await
}

pub(in crate::chat::toolkit) async fn run_under(
    rules: &ComputerSettings,
    screen: &dyn Screen,
    screens: &Screens,
    conversation_id: &str,
    input: &Value,
) -> Result<String, ChatError> {
    let action = input
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("screenshot");
    if action == "screenshot" {
        return screenshot(screen, screens, conversation_id).await;
    }
    let at = if takes_point(action, input) {
        Some(point(screens, conversation_id, input)?)
    } else {
        None
    };
    // Per-app rules: the window in front decides whether the action may run, asked just before it.
    if !rules.blocked_apps.is_empty() || !rules.only_apps.is_empty() {
        let window = screen.active_window().await;
        if !window.trim().is_empty() || !screen.nothing_open().await {
            app_allowed(rules, &window)?;
        }
    }
    let done = screen.act(action, at, input).await?;
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    let shot = screenshot(screen, screens, conversation_id)
        .await
        .unwrap_or_else(|e| format!("(No new screenshot: {e})"));
    Ok(format!("{done} {shot}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn per_app_rules_block_or_limit_windows() {
        let blocked = ComputerSettings {
            enabled: true,
            blocked_apps: vec!["Bank".into(), "  ".into()],
            only_apps: vec![],
            review_pause: None,
        };
        assert!(app_allowed(&blocked, "My Bank - Firefox")
            .unwrap_err()
            .to_string()
            .contains("“Bank”"));
        assert!(app_allowed(&blocked, "Terminal").is_ok());
        let only = ComputerSettings {
            enabled: true,
            blocked_apps: vec![],
            only_apps: vec!["gimp".into(), "Terminal".into()],
            review_pause: None,
        };
        assert!(app_allowed(&only, "image.png - GIMP").is_ok());
        assert!(app_allowed(&only, "Inbox - Mail")
            .unwrap_err()
            .to_string()
            .contains("only allowed"));
        assert!(app_allowed(&ComputerSettings::default(), "anything").is_ok());
        // A title that is not known can be any app's.
        for rules in [&blocked, &only] {
            for unknown in ["", " "] {
                let said = app_allowed(rules, unknown).unwrap_err().to_string();
                assert!(said.contains("is not known"), "{said}");
            }
        }
        let none = ComputerSettings {
            blocked_apps: vec!["  ".into()],
            ..Default::default()
        };
        assert!(app_allowed(&none, "").is_ok(), "no rules, as before");
    }

    /// On the person's own screen nothing says for certain that no window is open.
    #[tokio::test]
    async fn a_screen_that_cannot_tell_is_not_acted_on_under_a_rule() {
        struct Untitled(Mutex<bool>);
        #[async_trait::async_trait]
        impl Screen for Untitled {
            async fn capture(&self) -> Result<Vec<u8>, ChatError> {
                Err(ChatError::Invalid("no picture".into()))
            }
            async fn act(
                &self,
                action: &str,
                _: Option<(i64, i64)>,
                _: &Value,
            ) -> Result<String, ChatError> {
                *self.0.lock().unwrap() = true;
                Ok(action.into())
            }
            async fn active_window(&self) -> String {
                String::new()
            }
        }
        assert!(!HostScreen.nothing_open().await);
        let rule = ComputerSettings {
            blocked_apps: vec!["Bank".into()],
            ..Default::default()
        };
        for (rules, acts) in [(rule, false), (ComputerSettings::default(), true)] {
            let (screen, input) = (Untitled(Mutex::new(false)), json!({ "action": "type" }));
            let done = run_under(&rules, &screen, &Screens::default(), "c", &input).await;
            assert_eq!((done.is_ok(), *screen.0.lock().unwrap()), (acts, acts));
        }
    }

    #[test]
    fn screenshots_shrink_and_map_back() {
        let big = image::RgbImage::from_pixel(2560, 1440, image::Rgb([30, 30, 30]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(big)
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let (data, scale, w, h) = shrink(&png, MAX_WIDTH).unwrap();
        assert_eq!((w, h), (1280, 720));
        assert!((scale - 2.0).abs() < 1e-9);
        assert!(!data.is_empty());
        let screens = Screens::default();
        screens.scales.lock().unwrap().insert("c".into(), scale);
        assert_eq!(
            point(&screens, "c", &json!({ "x": 100, "y": 50 })).unwrap(),
            (200, 100)
        );
        assert!(point(&screens, "c", &json!({ "x": 1 })).is_err());
        // A screenshot only reads; a click can change things (the kernel's approval policy).
        let tool = cortex_kernel::tool::ChatTool {
            name: TOOL.into(),
            description: String::new(),
            parameters: json!({}),
            connector_id: Some(CONNECTOR.into()),
            tool_name: TOOL.into(),
            read_only: false,
        };
        assert!(cortex_kernel::approval::reads_only(
            &tool,
            &json!({ "action": "screenshot" })
        ));
        assert!(!cortex_kernel::approval::reads_only(
            &tool,
            &json!({ "action": "click" })
        ));
    }

    /// A screen that records what it was asked, as a machine's screen will be driven.
    struct FakeScreen(Mutex<Vec<String>>);

    #[async_trait::async_trait]
    impl Screen for FakeScreen {
        async fn capture(&self) -> Result<Vec<u8>, ChatError> {
            self.0.lock().unwrap().push("capture".into());
            let mut png = Vec::new();
            image::DynamicImage::ImageRgb8(image::RgbImage::new(2560, 1600))
                .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
                .unwrap();
            Ok(png)
        }
        async fn act(
            &self,
            action: &str,
            at: Option<(i64, i64)>,
            _input: &Value,
        ) -> Result<String, ChatError> {
            self.0.lock().unwrap().push(format!("{action} {at:?}"));
            Ok(format!("Done: {action}."))
        }
        async fn active_window(&self) -> String {
            "Terminal".into()
        }
    }

    #[tokio::test]
    async fn actions_go_through_the_screen_with_mapped_points() {
        let screen = FakeScreen(Mutex::new(Vec::new()));
        let screens = Screens::default();
        let shot = run_on(&screen, &screens, "c", &json!({ "action": "screenshot" }))
            .await
            .unwrap();
        assert!(shot.contains("1280×800"), "{shot}");
        assert!(take_image(&screens, "c").is_some());
        let done = run_on(
            &screen,
            &screens,
            "c",
            &json!({ "action": "click", "x": 100, "y": 50 }),
        )
        .await
        .unwrap();
        assert!(
            done.starts_with("Done: click. Screenshot attached"),
            "{done}"
        );
        // Text and keys take no point; a click with no point never reaches the screen.
        run_on(
            &screen,
            &screens,
            "c",
            &json!({ "action": "type", "text": "hi" }),
        )
        .await
        .unwrap();
        assert!(
            run_on(&screen, &screens, "c", &json!({ "action": "click" }))
                .await
                .is_err()
        );
        let calls = screen.0.lock().unwrap().clone();
        assert_eq!(
            calls,
            [
                "capture",
                "click Some((200, 100))",
                "capture",
                "type None",
                "capture"
            ]
        );
    }

    #[test]
    fn wayland_actions_become_ydotool_and_wtype_commands() {
        let plan = wayland_plan("double_click", Some((200, 100)), &json!({})).unwrap();
        assert_eq!(
            plan[0],
            [
                "ydotool",
                "mousemove",
                "--absolute",
                "-x",
                "200",
                "-y",
                "100"
            ]
        );
        assert_eq!(plan[1], ["ydotool", "click", "--repeat", "2", "0xC0"]);
        let keys = wayland_plan("key", None, &json!({ "keys": "ctrl+shift+t" })).unwrap();
        assert_eq!(
            keys[0],
            ["ydotool", "key", "29:1", "42:1", "20:1", "20:0", "42:0", "29:0"]
        );
        assert_eq!(ydotool_keys("Return").unwrap(), ["28:1", "28:0"]);
        assert_eq!(
            ydotool_keys("alt+F4").unwrap(),
            ["56:1", "62:1", "62:0", "56:0"]
        );
        assert_eq!(
            ydotool_keys("ctrl+1").unwrap(),
            ["29:1", "2:1", "2:0", "29:0"]
        );
        assert!(ydotool_keys("ctrl+nosuchkey").is_err());
        let scroll =
            wayland_plan("scroll", None, &json!({ "direction": "down", "amount": 5 })).unwrap();
        assert_eq!(
            scroll[0],
            ["ydotool", "mousemove", "--wheel", "-x", "0", "-y", "-5"]
        );
        assert_eq!(
            wayland_plan("type", None, &json!({ "text": "hi there" })).unwrap()[0],
            ["ydotool", "type", "--", "hi there"]
        );
        assert_eq!(
            wtype_keys("ctrl+shift+t"),
            ["-M", "ctrl", "-M", "shift", "-k", "t", "-m", "shift", "-m", "ctrl"]
        );
        assert_eq!(wtype_keys("Return"), ["-k", "Return"]);
    }
}
