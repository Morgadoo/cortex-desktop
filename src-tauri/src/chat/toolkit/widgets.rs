//! Answer widgets (change `answer-widgets-core`, W1): one model tool, `show(kind, params)`, that
//! puts a chart, a timer, a clock, a countdown or a few key figures in the answer.
//!
//! The model never writes markup: it fills a closed set of parameters, validated here, and the
//! window draws the widget natively (`webview/pages/app/chat/widgets/`). What the model reads
//! back is one line ([`summary`]), not the data, so a widget costs the context almost nothing
//! after it is shown. The call and its arguments are kept by the conversation like any tool call;
//! what the model never reads (when it was shown, a paused timer) is a
//! [`store::WidgetRecord`](crate::chat::store::WidgetRecord) beside them.
//!
//! The W2 kinds (map, weather, events, contact) are named in [`WidgetKind`] so a call to one gets
//! a clear answer; each becomes a variant of [`Widget`] when it is built.

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::chat::error::ChatError;
use crate::chat::store::{Conversation, WidgetRecord};
use crate::chat::tool_names::SHOW;

/// The version of every W1 kind's parameters. A new optional field keeps it; changing or
/// removing one raises it, and the reader accepts both.
pub const VERSION: u16 = 1;
/// Widgets one answer may show: more is a dashboard, which is a canvas app.
pub const MAX_PER_ANSWER: usize = 3;

/// Every kind the catalogue names, built or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetKind {
    Chart,
    Timer,
    Clock,
    Countdown,
    Stat,
    /// W2: a place, drawn without map tiles.
    Map,
    /// W2: a forecast, fetched by the app through the egress gate.
    Weather,
    /// W2: the person's calendar.
    Events,
    /// W2: a card from the person's contacts.
    Contact,
}

impl WidgetKind {
    const ALL: [WidgetKind; 9] = [
        Self::Chart,
        Self::Timer,
        Self::Clock,
        Self::Countdown,
        Self::Stat,
        Self::Map,
        Self::Weather,
        Self::Events,
        Self::Contact,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Chart => "chart",
            Self::Timer => "timer",
            Self::Clock => "clock",
            Self::Countdown => "countdown",
            Self::Stat => "stat",
            Self::Map => "map",
            Self::Weather => "weather",
            Self::Events => "events",
            Self::Contact => "contact",
        }
    }

    /// Whether this build draws the kind.
    fn built(self) -> bool {
        !matches!(
            self,
            Self::Map | Self::Weather | Self::Events | Self::Contact
        )
    }

    /// The kind's line in the tool's description, which is also what a wrong call is told.
    fn line(self) -> &'static str {
        match self {
            Self::Chart => "chart{type:bar|line|pie, title?, labels[], series[{name, values[]}], unit?}: one value per label; pie has one series",
            Self::Timer => "timer{seconds, label?}: counts down, up to 24 h",
            Self::Clock => "clock{zones?}: the time now; IANA zones such as Europe/Lisbon, none for local",
            Self::Countdown => "countdown{to, label?}: time left until YYYY-MM-DD or YYYY-MM-DDTHH:MM (local)",
            Self::Stat => "stat{title?, items[{label, value, unit?, delta?}]}: 1-6 key figures; delta is the % change",
            Self::Map | Self::Weather | Self::Events | Self::Contact => "",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }
}

/// A widget the window can draw: its kind and its parameters, as the `show` call carries them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "params", rename_all = "lowercase")]
pub enum Widget {
    Chart(Chart),
    Timer(Timer),
    Clock(Clock),
    Countdown(Countdown),
    Stat(Stat),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ChartType {
    Bar,
    Line,
    Pie,
}

/// Numbers as a picture: a small table of labels and one or more series.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Chart {
    #[serde(rename = "type")]
    pub chart_type: ChartType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 120))]
    pub title: Option<String>,
    #[schemars(length(min = 1, max = 60))]
    pub labels: Vec<String>,
    #[schemars(length(min = 1, max = 12))]
    pub series: Vec<Series>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 12))]
    pub unit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Series {
    #[serde(default)]
    #[schemars(length(max = 60))]
    pub name: String,
    /// One per label.
    pub values: Vec<f64>,
}

/// A countdown that runs in the answer, and tells the person when it ends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Timer {
    #[schemars(range(min = 1, max = 86400))]
    pub seconds: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 60))]
    pub label: Option<String>,
}

/// The time now, here or in other time zones.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Clock {
    /// IANA time zones; none shows the local time.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 6))]
    pub zones: Vec<String>,
}

/// The time left until a day or a local date and time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Countdown {
    /// `YYYY-MM-DD`, `YYYY-MM-DDTHH:MM[:SS]` in local time, or RFC 3339 with an offset.
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 60))]
    pub label: Option<String>,
}

/// A few key figures, each a number with its unit and change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Stat {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 120))]
    pub title: Option<String>,
    #[schemars(length(min = 1, max = 6))]
    pub items: Vec<Figure>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Figure {
    #[schemars(length(min = 1, max = 60))]
    pub label: String,
    pub value: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 12))]
    pub unit: Option<String>,
    /// The change, in percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<f64>,
}

/// What the person did to a timer since it was shown, written by the window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase", deny_unknown_fields)]
pub enum TimerState {
    #[serde(rename_all = "camelCase")]
    Running { ends_at: DateTime<Utc> },
    #[serde(rename_all = "camelCase")]
    Paused { left_ms: u64 },
}

/// The `show` tool, as every request offers it while widgets are on.
pub(crate) fn definition() -> (&'static str, String, Value) {
    let kinds: Vec<&str> = built().map(WidgetKind::name).collect();
    let lines: Vec<&str> = built().map(WidgetKind::line).collect();
    let description = format!(
        "Show a widget in your answer when it helps more than text. Kinds and params (? = optional):\n{}\nAt most {MAX_PER_ANSWER} per answer. You get a one-line summary back; don't repeat what the widget shows.",
        lines.join("\n")
    );
    let parameters = json!({
        "type": "object",
        "properties": {
            "kind": { "type": "string", "enum": kinds },
            "params": { "type": "object" }
        },
        "required": ["kind", "params"]
    });
    (SHOW, description, parameters)
}

fn built() -> impl Iterator<Item = WidgetKind> {
    WidgetKind::ALL.into_iter().filter(|k| k.built())
}

/// Reads and checks a `show` call's arguments. A model that puts the parameters beside `kind`
/// instead of in `params`, or sends `params` as a JSON string, is understood all the same.
fn parse(args: &Value) -> Result<Widget, ChatError> {
    let name = args.get("kind").and_then(Value::as_str).unwrap_or_default();
    let kinds = || built().map(WidgetKind::name).collect::<Vec<_>>().join(", ");
    let Some(kind) = WidgetKind::parse(name.trim()) else {
        return Err(invalid(format!(
            "Unknown widget kind \"{name}\". Kinds: {}.",
            kinds()
        )));
    };
    if !kind.built() {
        return Err(invalid(format!(
            "The {name} widget is not available yet. Kinds: {}.",
            kinds()
        )));
    }
    let params = match args.get("params") {
        Some(Value::String(text)) => serde_json::from_str(text).unwrap_or(Value::Null),
        Some(params) => params.clone(),
        None => {
            let mut rest = args.as_object().cloned().unwrap_or_default();
            rest.remove("kind");
            Value::Object(rest)
        }
    };
    let widget = serde_json::from_value::<Widget>(json!({ "kind": name, "params": params }))
        .map_err(|e| invalid(e.to_string()))
        .and_then(|w| check(&w).map(|()| w));
    widget.map_err(|e| {
        invalid(format!(
            "Invalid params for \"{name}\": {e}. Expected {}",
            kind.line()
        ))
    })
}

/// A check's answer: what is wrong, said for the model to correct.
type Checked = Result<(), ChatError>;

fn invalid(text: impl Into<String>) -> ChatError {
    ChatError::Invalid(text.into())
}

/// The limits the types do not say.
fn check(widget: &Widget) -> Checked {
    match widget {
        Widget::Chart(c) => check_chart(c),
        Widget::Timer(t) => {
            if !(1..=86_400).contains(&t.seconds) {
                return Err(invalid("seconds must be between 1 and 86400"));
            }
            short("label", t.label.as_deref(), 60)
        }
        Widget::Clock(c) => {
            if c.zones.len() > 6 {
                return Err(invalid("at most 6 zones"));
            }
            match c.zones.iter().find(|z| z.parse::<chrono_tz::Tz>().is_err()) {
                Some(bad) => Err(invalid(format!("\"{bad}\" is not an IANA time zone"))),
                None => Ok(()),
            }
        }
        Widget::Countdown(c) => {
            target(&c.to).ok_or_else(|| invalid(format!("\"{}\" is not a date", c.to)))?;
            short("label", c.label.as_deref(), 60)
        }
        Widget::Stat(s) => {
            if s.items.is_empty() || s.items.len() > 6 {
                return Err(invalid("give 1 to 6 items"));
            }
            short("title", s.title.as_deref(), 120)?;
            for item in &s.items {
                if item.label.trim().is_empty() {
                    return Err(invalid("every item needs a label"));
                }
                short("label", Some(&item.label), 60)?;
                short("unit", item.unit.as_deref(), 12)?;
                if !item.value.is_finite() || item.delta.is_some_and(|d| !d.is_finite()) {
                    return Err(invalid("values must be numbers"));
                }
            }
            Ok(())
        }
    }
}

fn check_chart(c: &Chart) -> Checked {
    if c.labels.is_empty() || c.labels.len() > 60 {
        return Err(invalid("give 1 to 60 labels"));
    }
    if c.series.is_empty() || c.series.len() > 12 {
        return Err(invalid("give 1 to 12 series"));
    }
    if c.chart_type == ChartType::Pie && c.series.len() != 1 {
        return Err(invalid("a pie chart has one series"));
    }
    short("title", c.title.as_deref(), 120)?;
    short("unit", c.unit.as_deref(), 12)?;
    for label in &c.labels {
        short("label", Some(label), 40)?;
    }
    for s in &c.series {
        short("series name", Some(&s.name), 60)?;
        if s.values.len() != c.labels.len() {
            return Err(invalid(format!(
                "series \"{}\" has {} values for {} labels",
                s.name,
                s.values.len(),
                c.labels.len()
            )));
        }
        if s.values.iter().any(|v| !v.is_finite()) {
            return Err(invalid("values must be numbers"));
        }
        if c.chart_type == ChartType::Pie
            && (s.values.iter().any(|v| *v < 0.0) || s.values.iter().sum::<f64>() <= 0.0)
        {
            return Err(invalid("a pie chart needs values of 0 or more, not all 0"));
        }
    }
    Ok(())
}

fn short(field: &str, text: Option<&str>, max: usize) -> Checked {
    match text {
        Some(t) if t.chars().count() > max => {
            Err(invalid(format!("{field} is over {max} characters")))
        }
        _ => Ok(()),
    }
}

/// When a countdown ends, in UTC, from `to` in local time unless it carries an offset.
fn target(to: &str) -> Option<DateTime<Utc>> {
    let to = to.trim();
    if let Ok(at) = DateTime::parse_from_rfc3339(to) {
        return Some(at.with_timezone(&Utc));
    }
    let naive = ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(to, f).ok())
        .or_else(|| {
            NaiveDate::parse_from_str(to, "%Y-%m-%d")
                .ok()
                .and_then(|d| d.and_hms_opt(0, 0, 0))
        })?;
    if !(1900..=2200).contains(&chrono::Datelike::year(&naive)) {
        return None;
    }
    naive
        .and_local_timezone(Local)
        .earliest()
        .map(|at| at.with_timezone(&Utc))
}

/// What the model reads back: one line saying what the person sees, not the data.
fn summary(widget: &Widget, now: DateTime<Utc>) -> String {
    let shown = match widget {
        Widget::Chart(c) => format!(
            "{} chart{} ({} labels, {} series)",
            match c.chart_type {
                ChartType::Bar => "bar",
                ChartType::Line => "line",
                ChartType::Pie => "pie",
            },
            quoted(c.title.as_deref()),
            c.labels.len(),
            c.series.len()
        ),
        Widget::Timer(t) => format!(
            "timer{} for {}, running until {} local time; the person is notified when it ends",
            quoted(t.label.as_deref()),
            duration(u64::from(t.seconds)),
            (now + chrono::Duration::seconds(i64::from(t.seconds)))
                .with_timezone(&Local)
                .format("%H:%M")
        ),
        Widget::Clock(c) if c.zones.is_empty() => "clock with the local time".into(),
        Widget::Clock(c) => format!("clock for {}", c.zones.join(", ")),
        Widget::Countdown(c) => {
            let left = target(&c.to).map_or(0, |at| (at - now).num_seconds());
            let when = if left >= 0 {
                format!("{} left", duration(left as u64))
            } else {
                format!("{} ago", duration(left.unsigned_abs()))
            };
            format!(
                "countdown{} to {} ({when})",
                quoted(c.label.as_deref()),
                c.to
            )
        }
        Widget::Stat(s) => format!(
            "{} key figure{}{}",
            s.items.len(),
            if s.items.len() == 1 { "" } else { "s" },
            quoted(s.title.as_deref())
        ),
    };
    format!("Shown: {shown}. Don't repeat what it shows.")
}

fn quoted(text: Option<&str>) -> String {
    text.filter(|t| !t.trim().is_empty())
        .map(|t| format!(" \"{}\"", t.trim()))
        .unwrap_or_default()
}

/// A span in words a person reads at a glance: "5 min", "1 h 30 min", "3 days".
fn duration(seconds: u64) -> String {
    let (days, hours, minutes) = (
        seconds / 86_400,
        seconds % 86_400 / 3600,
        seconds % 3600 / 60,
    );
    match (days, hours, minutes) {
        (0, 0, 0) => format!("{seconds} s"),
        (0, 0, m) if seconds.is_multiple_of(60) => format!("{m} min"),
        (0, 0, m) => format!("{m} min {} s", seconds % 60),
        (0, h, 0) => format!("{h} h"),
        (0, h, m) => format!("{h} h {m} min"),
        (1, _, _) => "1 day".into(),
        (d, _, _) => format!("{d} days"),
    }
}

/// The widget as text, for an exported chat and anything else that has no window: the same
/// facts a screen reader is given.
fn text(widget: &Widget) -> String {
    match widget {
        Widget::Chart(c) => {
            let unit = c
                .unit
                .as_deref()
                .map(|u| format!(" {u}"))
                .unwrap_or_default();
            let rows: Vec<String> = c
                .series
                .iter()
                .map(|s| {
                    let pairs: Vec<String> = c
                        .labels
                        .iter()
                        .zip(&s.values)
                        .map(|(l, v)| format!("{l} {}{unit}", number(*v)))
                        .collect();
                    if s.name.trim().is_empty() || c.series.len() == 1 {
                        pairs.join(", ")
                    } else {
                        format!("{}: {}", s.name.trim(), pairs.join(", "))
                    }
                })
                .collect();
            let title = c.title.as_deref().unwrap_or("Chart");
            format!("**{title}**: {}", rows.join("; "))
        }
        Widget::Timer(t) => format!(
            "Timer{}: {}",
            quoted(t.label.as_deref()),
            duration(u64::from(t.seconds))
        ),
        Widget::Clock(c) if c.zones.is_empty() => "Clock: local time".into(),
        Widget::Clock(c) => format!("Clock: {}", c.zones.join(", ")),
        Widget::Countdown(c) => format!("Countdown{} to {}", quoted(c.label.as_deref()), c.to),
        Widget::Stat(s) => {
            let items: Vec<String> = s
                .items
                .iter()
                .map(|f| {
                    let unit = f
                        .unit
                        .as_deref()
                        .map(|u| format!(" {u}"))
                        .unwrap_or_default();
                    let delta = f
                        .delta
                        .map(|d| format!(" ({}{}%)", if d > 0.0 { "+" } else { "" }, number(d)))
                        .unwrap_or_default();
                    format!("{} {}{unit}{delta}", f.label, number(f.value))
                })
                .collect();
            match s.title.as_deref() {
                Some(t) => format!("**{t}**: {}", items.join("; ")),
                None => items.join("; "),
            }
        }
    }
}

/// A number without a trailing ".0".
fn number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{}", (v * 1000.0).round() / 1000.0)
    }
}

/// The `show` call's text for an export: the widget, or nothing when it was refused.
pub(crate) fn export_text(args: &Value) -> Option<String> {
    parse(args).ok().map(|w| text(&w))
}

/// Runs `show`: checks the call and says what is shown.
pub(crate) fn show(args: &Value) -> Result<String, ChatError> {
    parse(args).map(|w| summary(&w, Utc::now()))
}

/// Whether this answer already shows [`MAX_PER_ANSWER`] widgets: the records of `show` calls
/// since the person's last message.
pub(crate) fn answer_is_full(conversation: &Conversation) -> bool {
    use rig_core::completion::message::{AssistantContent, Message, UserContent};
    let mut shown = 0;
    for message in conversation.messages.iter().rev() {
        match message {
            Message::User { content }
                if content.iter().any(|c| matches!(c, UserContent::Text(_))) =>
            {
                break
            }
            Message::Assistant(a) => {
                shown += a
                    .content
                    .iter()
                    .filter(|c| matches!(c, AssistantContent::ToolCall(call) if call.function.name.as_str() == SHOW && conversation.widgets.iter().any(|w| w.call_id == call.id.to_string())))
                    .count();
            }
            _ => {}
        }
    }
    shown >= MAX_PER_ANSWER
}

/// Keeps the record of a `show` call that drew a widget.
pub(crate) fn record<'a>(conversation: &'a mut Conversation, call_id: &str) -> &'a WidgetRecord {
    let index = conversation
        .widgets
        .iter()
        .position(|w| w.call_id == call_id)
        .unwrap_or_else(|| {
            conversation.widgets.push(WidgetRecord {
                call_id: call_id.to_string(),
                v: VERSION,
                at: Utc::now(),
                state: None,
            });
            conversation.widgets.len() - 1
        });
    &conversation.widgets[index]
}

/// Writes what the person did to a timer (paused it, added a minute), checked first.
pub(crate) fn set_state(
    config_dir: &std::path::Path,
    conversation_id: &str,
    call_id: &str,
    state: Value,
) -> Checked {
    let state: TimerState =
        serde_json::from_value(state).map_err(|e| invalid(format!("Not a timer's state: {e}")))?;
    crate::chat::store::update_widget_state(config_dir, conversation_id, |conversation| {
        use rig_core::completion::message::{AssistantContent, Message};
        let timer = conversation.messages.iter().rev().find_map(|message| {
            let Message::Assistant(a) = message else {
                return None;
            };
            a.content.iter().find_map(|item| {
                let AssistantContent::ToolCall(call) = item else {
                    return None;
                };
                (call.id.to_string() == call_id).then(|| {
                    call.function.name.as_str() == SHOW
                        && matches!(
                            parse(&Value::Object(call.function.arguments.clone())),
                            Ok(Widget::Timer(_))
                        )
                })
            })
        });
        if timer != Some(true) {
            return Err(invalid("That call is not a timer."));
        }
        let record = conversation
            .widgets
            .iter_mut()
            .find(|w| w.call_id == call_id)
            .ok_or_else(|| invalid("That widget is not in this chat."))?;
        record.state = Some(serde_json::to_value(state).map_err(ChatError::internal)?);
        Ok(())
    })
}

/// The JSON Schema of each built kind's parameters, as `docs/schemas/widgets/` publishes them.
#[cfg(test)]
fn schemas() -> Vec<(WidgetKind, Value)> {
    let of = |schema: schemars::Schema| schema.to_value();
    vec![
        (WidgetKind::Chart, of(schemars::schema_for!(Chart))),
        (WidgetKind::Timer, of(schemars::schema_for!(Timer))),
        (WidgetKind::Clock, of(schemars::schema_for!(Clock))),
        (WidgetKind::Countdown, of(schemars::schema_for!(Countdown))),
        (WidgetKind::Stat, of(schemars::schema_for!(Stat))),
    ]
}

#[cfg(test)]
mod tests;
