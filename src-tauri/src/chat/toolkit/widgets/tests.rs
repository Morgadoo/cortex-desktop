use super::*;
use crate::chat::store;
use rig_core::completion::message::{
    AssistantContent, AssistantMessage, CallId, Message, ToolName,
};

fn ok(args: Value) -> Widget {
    parse(&args).unwrap_or_else(|e| panic!("{args} was refused: {e}"))
}

fn refused(args: Value) -> String {
    match parse(&args) {
        Ok(w) => panic!("{args} was accepted as {w:?}"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn each_kind_reads_its_parameters() {
    let chart = ok(json!({ "kind": "chart", "params": {
        "type": "bar", "title": "Vendas", "labels": ["jan", "fev", "mar"],
        "series": [{ "name": "2026", "values": [10, 14, 9] }], "unit": "€" } }));
    assert!(
        matches!(&chart, Widget::Chart(c) if c.chart_type == ChartType::Bar && c.series[0].values == [10.0, 14.0, 9.0])
    );
    assert_eq!(
        ok(json!({ "kind": "timer", "params": { "seconds": 300, "label": "Chá" } })),
        Widget::Timer(Timer {
            seconds: 300,
            label: Some("Chá".into())
        })
    );
    assert!(
        matches!(ok(json!({ "kind": "clock", "params": {} })), Widget::Clock(c) if c.zones.is_empty())
    );
    ok(json!({ "kind": "clock", "params": { "zones": ["Europe/Lisbon", "Asia/Tokyo"] } }));
    ok(json!({ "kind": "countdown", "params": { "to": "2026-12-25", "label": "Natal" } }));
    ok(json!({ "kind": "countdown", "params": { "to": "2026-12-31T23:59" } }));
    ok(json!({ "kind": "countdown", "params": { "to": "2027-01-01T00:00:00+00:00" } }));
    ok(
        json!({ "kind": "stat", "params": { "title": "Dezembro", "items": [
        { "label": "Custo", "value": 13.9, "unit": "€", "delta": -4.5 },
        { "label": "Chats", "value": 42 } ] } }),
    );
}

#[test]
fn a_model_that_flattens_or_stringifies_params_is_understood() {
    // Small models put the parameters beside the kind, or send them as a JSON string.
    assert!(
        matches!(ok(json!({ "kind": "timer", "seconds": 60 })), Widget::Timer(t) if t.seconds == 60)
    );
    assert!(matches!(
        ok(json!({ "kind": "timer", "params": "{\"seconds\": 90}" })),
        Widget::Timer(t) if t.seconds == 90
    ));
}

#[test]
fn unknown_fields_and_kinds_are_refused_with_what_to_send() {
    let e = refused(json!({ "kind": "timer", "params": { "seconds": 60, "sound": "bell" } }));
    assert!(
        e.contains("unknown field") && e.contains("timer{seconds, label?}"),
        "{e}"
    );
    let e = refused(json!({ "kind": "gauge", "params": {} }));
    assert!(
        e.contains("Unknown widget kind") && e.contains("chart, timer, clock, countdown, stat"),
        "{e}"
    );
    // The W2 kinds are named, not built.
    let e = refused(json!({ "kind": "weather", "params": { "place": "Lisboa" } }));
    assert!(e.contains("not available yet"), "{e}");
}

#[test]
fn limits_the_types_do_not_say_are_checked() {
    let chart = |kind: &str, labels: Value, series: Value| json!({ "kind": "chart", "params": { "type": kind, "labels": labels, "series": series } });
    let e = refused(chart(
        "bar",
        json!(["a", "b"]),
        json!([{ "name": "x", "values": [1] }]),
    ));
    assert!(e.contains("1 values for 2 labels"), "{e}");
    assert!(refused(chart("bar", json!([]), json!([{ "values": [] }]))).contains("1 to 60 labels"));
    assert!(refused(chart(
        "pie",
        json!(["a"]),
        json!([{ "values": [1] }, { "values": [2] }])
    ))
    .contains("one series"));
    assert!(refused(chart(
        "pie",
        json!(["a", "b"]),
        json!([{ "values": [-1, 2] }])
    ))
    .contains("0 or more"));
    assert!(
        refused(chart("area", json!(["a"]), json!([{ "values": [1] }])))
            .contains("unknown variant")
    );
    let many: Vec<String> = (0..61).map(|i| i.to_string()).collect();
    let values: Vec<i32> = (0..61).collect();
    assert!(
        refused(chart("line", json!(many), json!([{ "values": values }])))
            .contains("1 to 60 labels")
    );
    assert!(
        refused(json!({ "kind": "timer", "params": { "seconds": 0 } }))
            .contains("between 1 and 86400")
    );
    assert!(
        refused(json!({ "kind": "timer", "params": { "seconds": 90000 } }))
            .contains("between 1 and 86400")
    );
    assert!(
        refused(json!({ "kind": "timer", "params": { "seconds": -5 } })).contains("invalid value")
    );
    assert!(
        refused(json!({ "kind": "clock", "params": { "zones": ["Mars/Base"] } }))
            .contains("not an IANA time zone")
    );
    assert!(
        refused(json!({ "kind": "countdown", "params": { "to": "next friday" } }))
            .contains("is not a date")
    );
    assert!(refused(json!({ "kind": "stat", "params": { "items": [] } })).contains("1 to 6 items"));
    let long = "x".repeat(61);
    assert!(
        refused(json!({ "kind": "timer", "params": { "seconds": 5, "label": long } }))
            .contains("over 60 characters")
    );
}

#[test]
fn the_model_reads_one_line_and_never_the_data() {
    let now = Utc::now();
    let chart = ok(json!({ "kind": "chart", "params": {
        "type": "bar", "title": "Vendas", "labels": ["jan", "fev", "mar"],
        "series": [{ "name": "2026", "values": [10, 14, 9] }] } }));
    let line = summary(&chart, now);
    assert_eq!(
        line,
        "Shown: bar chart \"Vendas\" (3 labels, 1 series). Don't repeat what it shows."
    );
    assert!(!line.contains("14") && !line.contains('\n'));
    let timer = summary(
        &ok(json!({ "kind": "timer", "params": { "seconds": 300 } })),
        now,
    );
    assert!(
        timer.starts_with("Shown: timer for 5 min, running until"),
        "{timer}"
    );
    let stat = summary(
        &ok(
            json!({ "kind": "stat", "params": { "items": [{ "label": "Custo", "value": 13.9 }] } }),
        ),
        now,
    );
    assert_eq!(stat, "Shown: 1 key figure. Don't repeat what it shows.");
    let soon = (Local::now() + chrono::Duration::days(3))
        .format("%Y-%m-%dT%H:%M")
        .to_string();
    let countdown = summary(
        &ok(json!({ "kind": "countdown", "params": { "to": soon } })),
        now,
    );
    assert!(
        countdown.contains("(2 days left)") || countdown.contains("(3 days left)"),
        "{countdown}"
    );
}

#[test]
fn an_export_reads_the_facts_the_widget_shows() {
    let args = json!({ "kind": "chart", "params": {
        "type": "bar", "title": "Vendas", "labels": ["jan", "fev", "mar"],
        "series": [{ "name": "2026", "values": [10, 14, 9.5] }], "unit": "€" } });
    assert_eq!(
        export_text(&args).unwrap(),
        "**Vendas**: jan 10 €, fev 14 €, mar 9.5 €"
    );
    let two = json!({ "kind": "chart", "params": { "type": "line", "labels": ["S1", "S2"],
        "series": [{ "name": "Cloud", "values": [3, 4] }, { "name": "Local", "values": [1, 2] }] } });
    assert_eq!(
        export_text(&two).unwrap(),
        "**Chart**: Cloud: S1 3, S2 4; Local: S1 1, S2 2"
    );
    let stat = json!({ "kind": "stat", "params": { "items": [{ "label": "Custo", "value": 13.9, "unit": "€", "delta": 12 }] } });
    assert_eq!(export_text(&stat).unwrap(), "Custo 13.9 € (+12%)");
    assert_eq!(
        export_text(&json!({ "kind": "timer", "params": { "seconds": 5400, "label": "Bolo" } }))
            .unwrap(),
        "Timer \"Bolo\": 1 h 30 min"
    );
    assert_eq!(export_text(&json!({ "kind": "gauge" })), None);
}

/// The definition goes out with every request: its size is the widgets' whole standing cost.
/// Counted as the lean-request test counts (a quarter of the characters), with the name.
#[test]
fn the_tool_costs_about_two_hundred_tokens() {
    let (name, description, parameters) = definition();
    let tokens = (name.len() + description.len() + parameters.to_string().len()) / 4;
    println!("show: ~{tokens} tokens\n{description}\n{parameters}");
    assert!(tokens <= 250, "the show tool grew to ~{tokens} tokens");
    for kind in WidgetKind::ALL {
        assert_eq!(
            description.contains(&format!("\n{}{{", kind.name())),
            kind.built(),
            "{kind:?}"
        );
    }
}

/// `docs/schemas/widgets/<kind>.v1.schema.json` are the published form of the parameters a chat
/// keeps; they come from the types. `CORTEX_WRITE_WIDGET_SCHEMAS=1` writes them again.
#[test]
fn the_published_schemas_match_the_types() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/schemas/widgets");
    for (kind, schema) in schemas() {
        let path = folder.join(format!("{}.v{VERSION}.schema.json", kind.name()));
        let text = format!("{}\n", serde_json::to_string_pretty(&schema).unwrap());
        if std::env::var_os("CORTEX_WRITE_WIDGET_SCHEMAS").is_some() {
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(&path, &text).unwrap();
        }
        let published = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            published,
            text,
            "{} is stale: run the test with CORTEX_WRITE_WIDGET_SCHEMAS=1",
            path.display()
        );
        // Every kind refuses fields it does not know, in the schema as in the code.
        assert_eq!(schema["additionalProperties"], json!(false), "{kind:?}");
    }
}

fn show_call(id: &str) -> Message {
    Message::Assistant(AssistantMessage::new(vec![AssistantContent::tool_call(
        id,
        ToolName::new(SHOW).unwrap(),
        json!({ "kind": "timer", "params": { "seconds": 60 } }),
    )]))
}

#[test]
fn an_answer_shows_at_most_three_and_a_new_message_starts_again() {
    let mut c = store::Conversation::new("w".into(), None, None);
    c.messages.push(Message::user("three timers and a fourth"));
    for i in 0..MAX_PER_ANSWER {
        assert!(!answer_is_full(&c));
        let id = format!("call_{i}");
        c.messages.push(show_call(&id));
        record(&mut c, &id);
        record(&mut c, &id);
        c.messages.push(Message::tool_result(
            CallId::from_wire(&id),
            ToolName::new(SHOW).unwrap(),
            "Shown.",
        ));
    }
    assert_eq!(c.widgets.len(), MAX_PER_ANSWER, "one record per call");
    assert!(answer_is_full(&c));
    c.messages.push(Message::user("another"));
    assert!(!answer_is_full(&c));
}

#[test]
fn a_timers_state_is_checked_before_it_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = store::Conversation::new("t".into(), None, None);
    c.messages.push(Message::user("tea"));
    c.messages.push(show_call("call_t"));
    record(&mut c, "call_t");
    store::save_conversation(dir.path(), &c).unwrap();

    set_state(
        dir.path(),
        "t",
        "call_t",
        json!({ "status": "paused", "leftMs": 42_000 }),
    )
    .unwrap();
    // The model finishes from the snapshot it took before the pause.
    c.messages.push(Message::assistant("Tea is brewing."));
    store::save_conversation(dir.path(), &c).unwrap();
    let saved = store::load_conversation(dir.path(), "t").unwrap();
    assert_eq!(saved.messages.len(), c.messages.len());
    assert_eq!(
        saved.widgets[0].state,
        Some(json!({ "status": "paused", "leftMs": 42_000 }))
    );
    set_state(
        dir.path(),
        "t",
        "call_t",
        json!({ "status": "running", "endsAt": "2026-12-18T10:05:00Z" }),
    )
    .unwrap();

    assert!(set_state(dir.path(), "t", "call_t", json!({ "status": "exploded" })).is_err());
    assert!(set_state(
        dir.path(),
        "t",
        "call_t",
        json!({ "status": "paused", "leftMs": 1, "html": "<b>" })
    )
    .is_err());
    assert!(set_state(
        dir.path(),
        "t",
        "call_x",
        json!({ "status": "paused", "leftMs": 1 })
    )
    .is_err());
}

#[test]
fn a_chart_cannot_accept_a_timer_state() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = store::Conversation::new("chart".into(), None, None);
    c.messages.push(Message::Assistant(AssistantMessage::new(vec![AssistantContent::tool_call(
        "call_t", ToolName::new(SHOW).unwrap(), json!({"kind":"chart","params":{"type":"bar","labels":["A"],"series":[{"values":[1]}]}}),
    )])));
    record(&mut c, "call_t");
    store::save_conversation(dir.path(), &c).unwrap();
    assert!(set_state(
        dir.path(),
        "chart",
        "call_t",
        json!({"status":"paused","leftMs":42})
    )
    .is_err());
    assert!(store::load_conversation(dir.path(), "chart")
        .unwrap()
        .widgets[0]
        .state
        .is_none());
}
