//! Trying an app out of sight (change `one-prompt-loop`): it is opened as the person has it, used
//! with a few steps, and what happened goes back to the model that made it.
//!
//! The model cannot see what it made, so it used to hand over apps that throw as they start or
//! that lack half of what was asked. The report says what the person would find: errors, things
//! the app's frame refuses, what the steps did, what the page shows, and a picture.
//!
//! It runs without the network, without Cortex's commands and with nothing kept, only on an app
//! of this chat, for a limited time. Linux only for now; elsewhere [`look`] gives `None`.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use regex::Regex;
use serde_json::{json, Map, Value};

use crate::chat::error::ChatError;

pub(in crate::chat) mod watch;
#[cfg(target_os = "linux")]
mod webkit;

/// Steps one trial makes at most.
pub(in crate::chat) const MAX_STEPS: usize = 30;
/// Under this share of the picture, the report says that a step hardly changed it.
const LITTLE: f64 = 0.01;
/// Characters of a `run` step.
const MAX_CODE: usize = 4_000;
/// Requests for the mouse by an app that has it, past which the report says so.
const AGAIN: u64 = 5;
/// Different errors listed.
const ERRORS: usize = 8;
/// Longest a key is held, and longest all steps of one trial may hold keys or wait, in seconds.
const HELD: f64 = 8.0;
const HOLDING: f64 = 40.0;

/// How a [`report`] says each thing that is wrong with an app as it opens.
const ERROR: &str = "Error: ";
const STUCK: &str = "It stopped answering, and was closed: something in it does not end.";
const BLANK: &str = "The page is blank: the whole picture has one colour.";

/// What one look at an app gave.
#[derive(Debug, Default)]
pub(crate) struct Look {
    /// What the page's scripts reported, in order (`trial/probe.js`).
    pub reports: Vec<Value>,
    /// JPEG pictures: once opened, and after the steps.
    pub pictures: Vec<Vec<u8>>,
    /// The largest share of the picture that differed while a step was made, by step.
    pub changed: Vec<(usize, f64)>,
    /// All of the first picture has one colour.
    pub blank: bool,
    /// The page did not answer within the limit.
    pub timed_out: bool,
}

/// A chat and one of its calls.
type Call = (String, String);

/// The pictures of a trial, by call, waiting to go to the model with its result.
#[derive(Default)]
pub(in crate::chat) struct Pictures(Mutex<HashMap<Call, Vec<Vec<u8>>>>);

impl Pictures {
    pub(in crate::chat) fn put(&self, chat: &str, call: &str, pictures: Vec<Vec<u8>>) {
        if let Ok(mut waiting) = self.0.lock() {
            waiting.insert((chat.into(), call.into()), pictures);
        }
    }

    /// Taken once.
    pub(in crate::chat) fn take(&self, chat: &str, call: &str) -> Vec<Vec<u8>> {
        let key = (chat.to_string(), call.to_string());
        self.0
            .lock()
            .ok()
            .and_then(|mut waiting| waiting.remove(&key))
            .unwrap_or_default()
    }
}

/// The `try` of a `canvas` call's `arguments`: its steps, none to only open the app. A call that
/// also changes the canvas is taken as that change.
pub(in crate::chat) fn asked(arguments: &Map<String, Value>) -> Option<&Value> {
    let steps = arguments.get("try").filter(|v| !v.is_null())?;
    let changes = ["content", "edits", "files", "page"].iter().any(|f| {
        arguments.get(*f).is_some_and(|v| match v {
            Value::Null => false,
            Value::String(text) => !text.trim().is_empty(),
            Value::Array(items) => !items.is_empty(),
            _ => true,
        })
    });
    (!changes).then_some(steps)
}

/// The field of a saved app's result that holds what the steps of the same call showed.
pub(in crate::chat) const TRIED: &str = "tried";

/// The `try` of a call that also changes the app, when it has steps: they are made once it is
/// saved. Left out in silence, as at first, they cost the model a call more. An empty list is what
/// a model writes that fills in every field.
pub(in crate::chat) fn asked_after(arguments: &Map<String, Value>) -> Option<&Value> {
    let steps = arguments
        .get("try")
        .filter(|_| asked(arguments).is_none())?;
    let some = match steps {
        Value::Array(steps) => !steps.is_empty(),
        Value::String(text) => !["", "[]"].contains(&text.trim()),
        _ => false,
    };
    some.then_some(steps)
}

/// The steps of `value`, or what is wrong with them.
pub(in crate::chat) fn steps_of(value: &Value) -> Result<Vec<Value>, ChatError> {
    let invalid = |text: String| Err(ChatError::Invalid(text));
    let written;
    // Some models write the list as text. Left out in silence, the app would only be opened, and
    // the model would think that its clicks do nothing.
    let value = match value.as_str().map(str::trim) {
        Some(text) if !text.is_empty() => match serde_json::from_str::<Value>(text) {
            Ok(value) => {
                written = value;
                &written
            }
            Err(error) => {
                return invalid(format!(
                    "`try` could not be read: {error}. It is a list of steps."
                ));
            }
        },
        _ => value,
    };
    let listed = match value {
        Value::Array(steps) => steps.clone(),
        // `{}`, `true` or an empty text: only open it.
        Value::Object(step) if !step.is_empty() => vec![value.clone()],
        _ => Vec::new(),
    };
    let mut steps = Vec::with_capacity(listed.len());
    for (n, mut step) in listed.into_iter().enumerate() {
        let kinds = [
            "click", "keys", "key", "type", "press", "move", "run", "wait",
        ];
        if let Some(fields) = step.as_object_mut() {
            fields.retain(|_, value| !value.is_null());
        }
        let mut made = kinds.iter().filter(|k| step.get(**k).is_some());
        let Some(kind) = made.next() else {
            return invalid(format!(
                "Step {} of `try` is not one of: {}.",
                n + 1,
                kinds.join(", ")
            ));
        };
        let also = made.next().filter(|also| **also != "wait");
        if let Some(also) = also {
            return invalid(format!(
                "Step {} of `try` has both `{kind}` and `{also}`. Nothing was tried: make them two steps.",
                n + 1
            ));
        }
        let button = step["press"].as_str().unwrap_or_default();
        let mouse = ["left", "right"]
            .iter()
            .any(|b| b.eq_ignore_ascii_case(button));
        if step.get("at").is_some() && !mouse {
            return invalid(format!(
                "Step {} of `try` has `at`, which goes only with `press` \"left\" or \"right\". Nothing was tried.",
                n + 1
            ));
        }
        let long = step[*kind].as_str().is_some_and(|t| t.len() > MAX_CODE);
        if long {
            return invalid(format!("Step {} of `try` is too long.", n + 1));
        }
        // A step that also waits is two: what it does, and then the wait.
        let wait = step.as_object_mut().filter(|_| *kind != "wait");
        let wait = wait.and_then(|fields| fields.remove("wait"));
        steps.push(step);
        steps.extend(wait.map(|seconds| json!({ "wait": seconds })));
    }
    Ok(steps)
}

/// Opens app `id` and makes `steps` in it, as many as one trial makes. `None` where apps cannot be
/// tried. The chat shows it live where `call` stands, if somebody looks there.
pub(in crate::chat) async fn look(
    app: Option<&tauri::AppHandle>,
    call: (&str, &str),
    config_dir: &std::path::Path,
    id: &str,
    steps: &[Value],
) -> Option<Look> {
    let steps = &steps[..steps.len().min(MAX_STEPS)];
    #[cfg(target_os = "linux")]
    {
        let app = app?;
        let stage = stage(app, call, steps.len());
        webkit::look(app, stage, config_dir, id, steps).await
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, call, config_dir, id, steps);
        None
    }
}

#[cfg(target_os = "linux")]
fn stage(app: &tauri::AppHandle, (chat, call): (&str, &str), of: usize) -> watch::Stage {
    use tauri::{Emitter, Manager};
    let trials = app.state::<crate::chat::ChatState>().part();
    let windows = app.clone();
    let tell = Arc::new(move |shown| {
        if let Err(e) = windows.emit(watch::EVENT, shown) {
            log::warn!("could not show a trial: {e}");
        }
    });
    watch::Stage::open(trials, (chat.into(), call.into()), of, tell)
}

/// Seconds that `step` holds a key or waits.
fn held(step: &Value) -> f64 {
    let seconds = step["seconds"].as_f64().or(step["wait"].as_f64());
    seconds.unwrap_or(0.0).clamp(0.0, HELD)
}

/// What is wrong with an app as it opens: its errors, without where or how often, a page with
/// nothing on it, and one that stopped answering.
pub(in crate::chat) fn faults(look: &Look) -> Vec<String> {
    faults_in(&report(look, &[]))
}

/// [`faults`], read from a [`report`].
pub(in crate::chat) fn faults_in(report: &str) -> Vec<String> {
    let place = regex::Regex::new(r"(?: \(line \d+\))?(?: \(\d+ times\))?$").ok();
    let mut found: Vec<String> = Vec::new();
    for line in report.lines() {
        let fault = match (line.strip_prefix(ERROR), &place) {
            (Some(error), Some(place)) => place.replace(error, "").into_owned(),
            (Some(error), None) => error.to_string(),
            (None, _) if [STUCK, BLANK].contains(&line) => line.to_string(),
            _ => continue,
        };
        if !found.contains(&fault) {
            found.push(fault);
        }
    }
    found
}

/// The files the app gave and the dialogs it asked the system for, each with the step during which
/// it did, none as it opened, and what became of it: the real frame asks where to save a file only
/// right after the person did something.
fn files(reports: &[Value], steps: &[Value]) -> Vec<(Option<usize>, String)> {
    let mut step = None;
    let mut files = Vec::new();
    for r in reports {
        if let Some(n) = r["begun"].as_u64() {
            step = Some(n as usize);
        }
        if let Some(what) = r["dialog"].as_str() {
            let said = format!("the user is asked to {what}, in a dialog that does not open here");
            files.push((step, said));
        }
        let Some(name) = r["file"].as_str() else {
            continue;
        };
        let does = |s: &Value| {
            ["click", "keys", "key", "press", "run"]
                .iter()
                .any(|kind| s.get(*kind).is_some())
        };
        let size = r["size"].as_u64().unwrap_or_default();
        let said = if !step.and_then(|n| steps.get(n)).is_some_and(does) {
            format!("the app offered the file {name:?}, which is refused: it can give one only right after a click")
        } else if size > super::downloads::LIMIT as u64 {
            format!("the app offered the file {name:?}, which is refused: it is larger than 25 MB")
        } else {
            let begins = &r["begins"];
            format!("the app gave the file {name:?} ({size} bytes), which the user saves where they choose; it begins {begins}")
        };
        files.push((step, said));
    }
    files
}

/// The errors of the page, each once, and what it asked for and did not get.
fn errors(look: &Look) -> Vec<String> {
    let mut out = Vec::new();
    let mut errors: Vec<(String, usize)> = Vec::new();
    for r in &look.reports {
        let Some(text) = r["error"].as_str() else {
            continue;
        };
        let text = match r["line"].as_u64() {
            Some(line) if line > 0 => format!("{text} (line {line})"),
            _ => text.to_string(),
        };
        match errors.iter_mut().find(|(e, _)| *e == text) {
            Some((_, times)) => *times += 1,
            None => errors.push((text, 1)),
        }
    }
    if errors.is_empty() && !look.timed_out {
        out.push("No errors.".into());
    }
    for (text, times) in errors.iter().take(ERRORS) {
        let times = if *times > 1 {
            format!(" ({times} times)")
        } else {
            String::new()
        };
        out.push(format!("{ERROR}{text}{times}"));
    }
    let mut refused: Vec<String> = Vec::new();
    for r in &look.reports {
        let line = match (&r["blocked"], &r["missing"]) {
            (Value::String(url), _) => format!("Refused: {url}. An app has no network."),
            (_, Value::String(url)) => format!("Did not load: {url}"),
            _ => continue,
        };
        if !refused.contains(&line) && refused.len() < ERRORS {
            refused.push(line);
        }
    }
    out.extend(refused);
    out
}

/// What became of a step: what the page answered, and how much of the picture changed.
fn went(answer: Option<&Value>, changed: Option<&(usize, f64)>) -> String {
    match answer {
        None => "no answer".to_string(),
        Some(r) if r["failed"].is_string() => {
            format!("failed: {}", r["failed"].as_str().unwrap_or_default())
        }
        Some(r) if r["value"].is_string() => {
            format!("gave {}", r["value"].as_str().unwrap_or_default())
        }
        Some(r) => match r["came"].as_str() {
            Some(words) if !words.is_empty() => {
                format!("done, and this came onto the page: {}", json!(words))
            }
            _ => match changed {
                Some((_, share)) if *share == 0.0 => {
                    "done, and nothing in the picture changed".into()
                }
                Some((_, share)) if *share < LITTLE => {
                    let share = (share * 100.0).max(0.01);
                    format!("done, and the picture hardly changed ({share:.2} %)")
                }
                Some((_, share)) => {
                    format!("done; {:.0} % of the picture changed", share * 100.0)
                }
                None => "done".into(),
            },
        },
    }
}

/// What became of step `n`.
fn how(look: &Look, n: usize) -> String {
    let mut reports = look.reports.iter();
    let answer = reports.find(|r| r["step"].as_u64() == Some(n as u64));
    went(answer, look.changed.iter().find(|(step, _)| *step == n))
}

/// Whether the code of a `run` step clicks, or sets something that is not its own. Read from the
/// text, so what a function of the app's sets is not seen.
fn by_code(code: &str) -> bool {
    static PARTS: LazyLock<[Regex; 3]> = LazyLock::new(|| {
        [
            r#"(?s)'(?:[^'\\\n]|\\.)*'|"(?:[^"\\\n]|\\.)*"|`(?:[^`\\]|\\.)*`|//[^\n]*"#,
            r"\.click\(|dispatchEvent\(|\)\??\.[\w$.]+\s*[-+*/]?=(?:[^=>]|$)",
            r"(?:^|[^.\w$])([A-Za-z_$][\w$]*)((?:\??\.[\w$]+|\[[^\[\]]*\])*)\s*(?:(?:[-+*/%|&^]|\?\?|\|\||&&)?=(?:[^=>]|$)|\+\+|--)",
        ]
        .map(|part| Regex::new(part).expect("a fixed pattern"))
    });
    let [texts, acts, sets] = &*PARTS;
    let code = texts.replace_all(code, "''");
    let own = |name: &str, path: &str| {
        let name = regex::escape(name);
        let is = |how: String| Regex::new(&how).is_ok_and(|how| how.is_match(&code));
        let made = is(format!(
            r"\b(?:let|const|var)\b[^;]*?[^.\w$]{name}\s*(?:[=,;}}\]]|of\b|in\b|$)|(?:^|[^.\w$]){name}\s*(?:,[^()]*)?\)?\s*=>"
        ));
        // A name of its own for something of the app's is the app's.
        let fresh = || is(format!(r"[^.\w$]{name}\s*=\s*(?:[{{\[\d']|new\b)"));
        made && (path.is_empty() || fresh())
    };
    // A mark left on the window for a later step is its own too.
    let mark = |name: &str, path: &str| name == "window" && path.matches('.').count() == 1;
    acts.is_match(&code)
        || sets.captures_iter(&code).any(|set| {
            let (name, path) = (&set[1], &set[2]);
            !own(name, path) && !mark(name, path)
        })
}

/// What does not fit where the person first has the app, a card of the chat.
fn in_the_chat(report: &Value) -> Option<String> {
    let (width, over) = (report["fit"].as_u64()?, report["over"].as_u64()?);
    let past = report["past"].as_array().into_iter().flatten();
    let past = Vec::from_iter(past.filter_map(Value::as_str)).join(", ");
    (over > 1).then(|| {
        let what = if past.is_empty() { String::new() } else { format!(": {past}") };
        format!(
            "In the chat the app is {width} pixels wide, and there it is {over} pixels wider than its frame{what}. The user has to move it sideways: let it wrap or shrink."
        )
    })
}

/// The page as the last step left it: what is on it, and what is wrong with it.
fn page_now(look: &Look) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(page) = look.reports.iter().rev().find(|r| r["text"].is_string()) {
        let controls: Vec<&str> = page["controls"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|c| !c.is_empty())
            .collect();
        out.push(format!(
            "On the page now: {}",
            json!({ "title": page["title"], "text": page["text"], "controls": controls })
        ));
        if let Some(again) = page["again"].as_u64().filter(|n| *n > AGAIN) {
            out.push(format!(
                "The app asked for the mouse {again} times more while it had it. Asked from its own `pointerlockchange`, that never ends, and all that the handler does is done again each time, such as clearing the keys that are held."
            ));
        }
        if page["held"] == true && !controls.is_empty() {
            out.push(
                "The app has the mouse captured, so the user has no pointer for these controls."
                    .into(),
            );
        }
        if page["wide"] == true {
            out.push("It is wider than the window.".into());
        }
    }
    out.extend(look.reports.iter().rev().find_map(in_the_chat));
    let mut faint: Vec<&str> = Vec::new();
    for name in look.reports.iter().filter_map(|r| r["faint"].as_array()) {
        for name in name.iter().filter_map(Value::as_str) {
            if !faint.contains(&name) && faint.len() < ERRORS {
                faint.push(name);
            }
        }
    }
    if !faint.is_empty() {
        out.push(format!(
            "Hard to read, the text has almost the colour of what is behind it: {}",
            json!(faint)
        ));
    }
    out
}

/// What the model reads of `look`.
pub(in crate::chat) fn report(look: &Look, steps: &[Value]) -> String {
    let mut out = vec![
        "The app was opened out of sight, started afresh with nothing of earlier trials, in the same frame the user has: no network, 1280 x 800. It is drawn here without the graphics card, so what moves takes longer than the user will see, and how slow it is says nothing of theirs."
            .to_string(),
    ];
    let holding: f64 = steps.iter().take(MAX_STEPS).map(held).sum();
    if look.timed_out && holding > HOLDING {
        out.push(format!(
            "The trial was over before its steps were: they wait {holding:.0} s together, and one trial has {HOLDING:.0} s for that. Reach a late state with `run`."
        ));
    } else if look.timed_out {
        out.push(STUCK.into());
    }
    if look.blank {
        out.push(BLANK.into());
    }
    out.extend(errors(look));
    let files = files(&look.reports, steps);
    let opening = files.iter().filter(|(step, _)| step.is_none());
    out.extend(opening.map(|(_, file)| format!("As it opened, {file}.")));
    for (n, step) in steps.iter().take(MAX_STEPS).enumerate() {
        let what = crate::support::text::clip(step.to_string(), 120);
        let went = how(look, n);
        let gave: String = files
            .iter()
            .filter(|(step, _)| *step == Some(n))
            .map(|(_, file)| format!("; {file}"))
            .collect();
        out.push(format!("Step {}: {what}: {went}{gave}", n + 1));
    }
    if steps.len() > MAX_STEPS {
        out.push(format!(
            "The other {} steps were not made: one trial makes {MAX_STEPS}.",
            steps.len() - MAX_STEPS
        ));
    }
    let made = steps.iter().take(MAX_STEPS).enumerate();
    let made = made.filter(|(_, step)| step["run"].as_str().is_some_and(by_code));
    let made = Vec::from_iter(made.map(|(n, _)| (n + 1).to_string()));
    if !made.is_empty() {
        out.push(format!(
            "Clicked or set by code, so not shown to work for the user: step {}.",
            made.join(", ")
        ));
    }
    out.extend(page_now(look));
    if !look.pictures.is_empty() {
        out.push(
            match look.pictures.len() {
                1 => "The picture shows it after it opened.",
                _ => "The pictures show it after it opened and after the steps.",
            }
            .into(),
        );
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trial_is_only_what_asks_for_nothing_else() {
        let asks = |arguments: Value| asked(arguments.as_object().unwrap()).is_some();
        assert!(asks(json!({ "id": "a", "try": [] })));
        assert!(asks(
            json!({ "id": "a", "try": [{ "click": "Start" }], "edits": [] })
        ));
        assert!(!asks(json!({ "id": "a", "try": [], "content": "<p>" })));
        assert!(!asks(json!({ "id": "a" })));
        let after = |arguments: Value| asked_after(arguments.as_object().unwrap()).is_some();
        assert!(after(json!({ "try": [{ "wait": 1 }], "content": "<p>" })));
        assert!(!after(json!({ "try": [], "content": "<p>" })));
        assert!(!after(json!({ "id": "a", "try": [{ "wait": 1 }] })));
    }

    #[test]
    fn a_report_says_what_is_wrong_as_the_app_opens() {
        let error = |line: u64| json!({ "error": "x is null", "line": line });
        let look = Look {
            reports: vec![error(3), error(3), error(9), json!({ "missing": "a.png" })],
            blank: true,
            ..Look::default()
        };
        let text = report(&look, &[]);
        assert!(text.contains("x is null (line 3) (2 times)"), "{text}");
        // The line moves with every change, and a picture that does not load is no error.
        assert_eq!(faults(&look), [BLANK, "x is null"]);
        assert!(faults(&Look::default()).is_empty());
    }

    #[test]
    fn steps_are_checked_before_anything_opens() {
        assert_eq!(steps_of(&json!([])).unwrap().len(), 0);
        assert_eq!(steps_of(&json!({})).unwrap().len(), 0);
        assert_eq!(steps_of(&json!({ "click": "Start" })).unwrap().len(), 1);
        assert_eq!(steps_of(&json!([{ "wait": 2 }])).unwrap().len(), 1);
        assert_eq!(steps_of(&json!("")).unwrap().len(), 0);
        let written = json!("[{\"click\":\"Start\"},{\"wait\":2}]");
        assert_eq!(steps_of(&written).unwrap().len(), 2);
        assert!(steps_of(&json!("click Start")).is_err());
        assert!(steps_of(&json!([{ "jump": 1 }])).is_err());
        assert!(steps_of(&json!([{ "run": "x".repeat(MAX_CODE + 1) }])).is_err());
    }

    #[test]
    fn a_trial_that_waits_too_long_is_no_fault_of_the_app() {
        let look = Look {
            timed_out: true,
            ..Look::default()
        };
        let waits = |times: usize| report(&look, &vec![json!({ "wait": 9 }); times]);
        let long = waits(6);
        assert!(long.contains("they wait 48 s together"), "{long}");
        assert!(faults_in(&long).is_empty(), "{long}");
        assert_eq!(faults_in(&waits(5)), [STUCK]);
    }

    #[test]
    fn a_step_is_made_whole_or_refused() {
        let steps = steps_of(&json!([
            { "press": "Left", "at": [640, 311], "wait": 1 },
            { "wait": 2, "click": null },
            { "run": "return 1", "wait": 3 },
        ]));
        let whole = json!([
            { "press": "Left", "at": [640, 311] },
            { "wait": 1 },
            { "wait": 2 },
            { "run": "return 1" },
            { "wait": 3 },
        ]);
        assert_eq!(Value::from(steps.unwrap()), whole);
        let why = |step: Value| steps_of(&json!([step])).unwrap_err().to_string();
        let two = why(json!({ "run": "return 1", "type": "a" }));
        assert!(two.contains("both `type` and `run`"), "{two}");
        let at = why(json!({ "click": "10", "at": [230, 190] }));
        assert!(at.contains("goes only with `press`"), "{at}");
        assert!(why(json!({ "press": "at", "at": [1, 1] })).contains("`at`"));
    }

    #[test]
    fn a_list_longer_than_one_trial_is_made_as_far_as_it_goes() {
        let steps = steps_of(&json!(vec![json!({ "key": "w" }); MAX_STEPS + 2])).unwrap();
        let text = report(&Look::default(), &steps);
        assert!(text.contains(&format!("Step {MAX_STEPS}: ")), "{text}");
        assert!(
            !text.contains(&format!("Step {}: ", MAX_STEPS + 1)),
            "{text}"
        );
        assert!(text.contains("The other 2 steps were not made"), "{text}");
    }

    #[test]
    fn the_report_says_what_the_person_would_find() {
        let steps = [
            json!({ "click": "Start" }),
            json!({ "run": "return 1" }),
            json!({ "key": "Space" }),
            json!({ "key": "w" }),
            json!({ "key": "a" }),
        ];
        let look = Look {
            reports: vec![
                json!({ "error": "x is not defined", "line": 12 }),
                json!({ "error": "x is not defined", "line": 12 }),
                json!({ "blocked": "https://example.org/a.js", "kind": "script-src" }),
                json!({ "blocked": "https://example.org/a.js", "kind": "script-src" }),
                json!({ "step": 0, "failed": "nothing on the page is called \"Start\"" }),
                json!({ "step": 1, "value": "1" }),
                json!({ "step": 2, "done": true, "came": "" }),
                json!({ "step": 3, "done": true, "came": "" }),
                json!({ "step": 4, "done": true, "came": "" }),
                json!({ "faint": ["Easy"] }),
                json!({ "title": "T", "text": "Hello", "controls": ["Go", ""], "held": true, "again": 90, "wide": true, "faint": ["Easy", "Hard"] }),
            ],
            pictures: vec![vec![0], vec![0]],
            changed: vec![(2, 0.0), (3, 0.0004), (4, 0.3)],
            blank: true,
            timed_out: false,
        };
        let text = report(&look, &steps);
        for part in [
            "x is not defined (line 12) (2 times)",
            "blank",
            "https://example.org/a.js",
            "nothing on the page is called",
            "gave 1",
            "{\"key\":\"Space\"}: done, and nothing in the picture changed\n",
            "{\"key\":\"w\"}: done, and the picture hardly changed (0.04 %)\n",
            "{\"key\":\"a\"}: done; 30 % of the picture changed\n",
            "\"controls\":[\"Go\"]",
            "has the mouse captured",
            "asked for the mouse 90 times more",
            "wider",
            "behind it: [\"Easy\",\"Hard\"]",
            "after the steps",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert_eq!(text.matches("Refused: ").count(), 1);
        let fit = |over: u64, past: &[&str]| {
            let reports = vec![json!({ "fit": 818, "over": over, "past": past })];
            report(
                &Look {
                    reports,
                    ..Look::default()
                },
                &[],
            )
        };
        let narrow = fit(182, &["<table>.plan (1000 px)"]);
        assert!(
            narrow.contains("818 pixels wide, and there it is 182 pixels wider"),
            "{narrow}"
        );
        assert!(narrow.contains("<table>.plan (1000 px)"), "{narrow}");
        assert!(!fit(0, &[]).contains("wider than its frame"));
        let good = report(&Look::default(), &[]);
        assert!(good.contains("No errors."), "{good}");
        for text in [&text, &good] {
            let first = text.lines().next().unwrap_or_default();
            assert!(first.contains("started afresh"), "{first}");
        }
    }

    #[test]
    fn a_step_that_clicks_or_sets_by_code_is_named() {
        for code in [
            "document.querySelector('#sell').click(); return gold",
            "gold = 500; return gold",
            "S.hero.x += 40; return S.hero.x",
            "const h = game.state(); h.x = 4; return h.x",
            "document.getElementById('name').value = 'Ana'",
            "canvas.dispatchEvent(new MouseEvent('click'))",
            "rows.forEach(r => { r.done = true })",
        ] {
            assert!(by_code(code), "{code}");
        }
        for code in [
            "return gold",
            "const a = gold, b = lives; return a === b || a >= 3",
            "let n = 0; for (const r of rows) n += r.sum; return n",
            "const o = {}; for (const r of rows) { o[r.id] = r.sum } return o",
            "const o = {}; o.gold = gold; return o",
            "window.before = gold; return gold",
            "return 'x = 1; b.click()'",
            "return rows.map(r => r.sum)",
        ] {
            assert!(!by_code(code), "{code}");
        }
        let steps = [
            json!({ "click": "Start" }),
            json!({ "run": "gold = 500" }),
            json!({ "run": "return gold" }),
            json!({ "run": "sell.click()" }),
        ];
        let text = report(&Look::default(), &steps);
        assert!(text.contains("for the user: step 2, 4."), "{text}");
        assert!(!report(&Look::default(), &steps[..1]).contains("by code"));
    }

    #[test]
    fn a_file_is_given_after_a_click_and_refused_when_nobody_asked_for_it() {
        let file = |name: &str, size: usize| json!({ "file": name, "size": size, "begins": "Date;Amount" });
        let look = Look {
            reports: vec![
                file("early.csv", 9),
                json!({ "begun": 0 }),
                json!({ "step": 0, "done": true }),
                file("list.csv", 1_200),
                file("all.zip", super::super::downloads::LIMIT + 1),
                json!({ "begun": 1 }),
                file("late.csv", 9),
                json!({ "step": 1, "done": true }),
            ],
            ..Look::default()
        };
        let text = report(&look, &[json!({ "click": "Export" }), json!({ "wait": 5 })]);
        for part in [
            "As it opened, the app offered the file \"early.csv\", which is refused",
            "Step 1: {\"click\":\"Export\"}: done; the app gave the file \"list.csv\" (1200 bytes), which the user saves where they choose; it begins \"Date;Amount\"; the app offered the file \"all.zip\", which is refused: it is larger",
            "Step 2: {\"wait\":5}: done; the app offered the file \"late.csv\", which is refused",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(faults(&look).is_empty(), "it opens well");
    }
}
