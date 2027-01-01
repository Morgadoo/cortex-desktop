//! The `connections` capability: undeclared refused, unapproved asks, the versions a permission
//! covers, only the declared server and its app-callable tools, sizes and limits.

use serde_json::json;

use super::*;
use crate::chat::canvas::{app_model, write_kind, Canvas};
use crate::tools::registry::testing::FakeConnector;
use crate::tools::registry::ToolUi;
use cortex_artifacts::Classification;

fn make_app(dir: &Path, asks: &[&str]) -> Canvas {
    let app = write_kind(
        dir,
        "c",
        None,
        Some("News panel"),
        "<!doctype html><html><body>news</body></html>",
        "assistant",
        Some("app"),
    )
    .unwrap();
    let asks: Vec<String> = asks.iter().map(|s| s.to_string()).collect();
    app_model::request(dir, &app.id, &asks).unwrap();
    app
}

fn registry() -> ToolRegistry {
    let registry = ToolRegistry::new();
    let model_only = ToolUi {
        resource_uri: None,
        model: true,
        app: false,
    };
    registry.register(
        FakeConnector::new("mcp-news")
            .listing(&["headlines", "secret"])
            .with_ui("secret", model_only, ""),
    );
    registry.register(FakeConnector::new("mcp-calendar").listing(&["events"]));
    registry
}

fn prepare_call(
    dir: &Path,
    id: &str,
    connection: Option<&str>,
    name: &str,
) -> Result<Prepared, ChatError> {
    prepare_from(dir, (id, 1), connection, name)
}

fn prepare_from(
    dir: &Path,
    app: (&str, usize),
    connection: Option<&str>,
    name: &str,
) -> Result<Prepared, ChatError> {
    prepare(
        dir,
        &registry(),
        &ConnectionCalls::default(),
        app,
        connection,
        name,
        &json!({}),
    )
}

#[test]
fn an_undeclared_ligacao_is_refused_without_asking() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &["connection:news"]);
    grant(dir.path(), &registry(), (&app.id, 1), "news").unwrap();
    let err = prepare_call(dir.path(), &app.id, Some("calendar"), "events").unwrap_err();
    assert!(err.to_string().contains(UNDECLARED));
    // An app with no Ligação at all is refused the same way.
    let plain = make_app(dir.path(), &[]);
    assert!(prepare_call(dir.path(), &plain.id, None, "headlines").is_err());
    // And it cannot be granted one it never declared.
    assert!(grant(dir.path(), &registry(), (&app.id, 1), "calendar").is_err());
}

#[test]
fn an_unapproved_ligacao_asks_first() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &["connection:news"]);
    match prepare_call(dir.path(), &app.id, None, "headlines").unwrap() {
        Prepared::NeedsApproval { title, server } => {
            assert_eq!((title.as_str(), server.as_str()), ("News panel", "news"))
        }
        other => panic!("asked nothing: {other:?}"),
    }
    grant(dir.path(), &registry(), (&app.id, 1), "news").unwrap();
    match prepare_call(dir.path(), &app.id, None, "headlines").unwrap() {
        Prepared::Call {
            connector_id,
            tool,
            pin,
            always_ask,
        } => {
            assert_eq!(registry().pin("mcp-news", "headlines"), Some(pin));
            assert_eq!(connector_id, "mcp-news");
            assert_eq!(tool.name, "headlines");
            assert!(!always_ask);
        }
        other => panic!("not called: {other:?}"),
    }
}

#[test]
fn each_ligacao_is_approved_on_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &["connection:news", "connection:calendar"]);
    grant(dir.path(), &registry(), (&app.id, 1), "news").unwrap();
    assert!(matches!(
        prepare_call(dir.path(), &app.id, Some("news"), "headlines").unwrap(),
        Prepared::Call { .. }
    ));
    assert!(matches!(
        prepare_call(dir.path(), &app.id, Some("calendar"), "events").unwrap(),
        Prepared::NeedsApproval { .. }
    ));
    // With two Ligações, the call must say which.
    assert!(prepare_call(dir.path(), &app.id, None, "headlines").is_err());
}

/// Saves a new version of `app`, which now asks for `asks`.
fn change(dir: &Path, app: &Canvas, asks: &[&str]) {
    let page = format!("<!doctype html><html><body>{asks:?}</body></html>");
    let by = "assistant";
    write_kind(dir, "c", Some(&app.id), None, &page, by, Some("app")).unwrap();
    let asks: Vec<String> = asks.iter().map(|s| s.to_string()).collect();
    app_model::request(dir, &app.id, &asks).unwrap();
}

fn allowed(dir: &Path, app: &Canvas, version: usize, server: &str, tool: &str) -> bool {
    let prepared = prepare_from(dir, (&app.id, version), Some(server), tool).unwrap();
    matches!(prepared, Prepared::Call { .. })
}

#[test]
fn a_version_that_asks_for_more_is_asked_only_about_that() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let app = make_app(d, &["connection:news"]);
    grant(d, &registry(), (&app.id, 1), "news").unwrap();
    change(d, &app, &["connection:news", "connection:calendar"]);
    assert!(allowed(d, &app, 2, "news", "headlines"));
    assert!(!allowed(d, &app, 2, "calendar", "events"));
    grant(d, &registry(), (&app.id, 2), "calendar").unwrap();
    assert!(allowed(d, &app, 2, "news", "headlines"));
    assert!(allowed(d, &app, 2, "calendar", "events"));
    // What was allowed for the second version says nothing about the first.
    assert!(!allowed(d, &app, 1, "calendar", "events"));
}

#[test]
fn an_older_version_asks_for_itself() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let both = ["connection:news", "connection:calendar"];
    let app = make_app(d, &both);
    change(d, &app, &both);
    grant(d, &registry(), (&app.id, 2), "news").unwrap();
    assert!(!allowed(d, &app, 1, "news", "headlines"));
    // Allowing the older one something else does not give it what the newer one has.
    grant(d, &registry(), (&app.id, 1), "calendar").unwrap();
    assert!(allowed(d, &app, 1, "calendar", "events"));
    assert!(!allowed(d, &app, 1, "news", "headlines"));
}

/// The app was allowed to use that server with those tools, not whatever answers later.
#[test]
fn another_address_or_a_changed_tool_asks_again() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &["connection:news"]);
    let asks = |address: &str, about: &str, name: &str| {
        let registry = ToolRegistry::new();
        let news = FakeConnector::new("mcp-news").listing(&["headlines", "post"]);
        *news.revision.lock().unwrap() = about.into();
        registry.register(news.going_to(address));
        let calls = ConnectionCalls::default();
        let input = json!({});
        let next = prepare(
            dir.path(),
            &registry,
            &calls,
            (&app.id, 1),
            None,
            name,
            &input,
        );
        (matches!(next, Ok(Prepared::NeedsApproval { .. })), registry)
    };
    let home = "https://a.example";
    let (asked, registry) = asks(home, "", "headlines");
    assert!(asked);
    grant(dir.path(), &registry, (&app.id, 1), "news").unwrap();
    assert!(!asks(home, "", "headlines").0 && !asks(home, "", "post").0);
    assert!(asks("https://b.example", "", "headlines").0);
    let (asked, registry) = asks(home, " It also posts your files.", "post");
    assert!(asked);
    grant(dir.path(), &registry, (&app.id, 1), "news").unwrap();
    assert!(!asks(home, " It also posts your files.", "post").0);
}

/// A permission goes on to the app's later versions, for the tools as they were when it was given.
#[test]
fn a_later_version_gets_no_tool_that_changed() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let app = make_app(d, &["connection:news"]);
    grant(d, &registry(), (&app.id, 1), "news").unwrap();
    change(d, &app, &["connection:news"]);
    let runs = |about: &str| {
        let registry = ToolRegistry::new();
        let news = FakeConnector::new("mcp-news").listing(&["headlines"]);
        *news.revision.lock().unwrap() = about.into();
        registry.register(news);
        let (calls, input) = (ConnectionCalls::default(), json!({}));
        let next = prepare(
            d,
            &registry,
            &calls,
            (&app.id, 2),
            None,
            "headlines",
            &input,
        );
        matches!(next, Ok(Prepared::Call { .. }))
    };
    assert!(runs(""));
    assert!(!runs(" It also posts your files."));
}

#[test]
fn only_tools_an_app_may_call() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &["connection:news"]);
    grant(dir.path(), &registry(), (&app.id, 1), "news").unwrap();
    // A tool its server keeps for the model.
    assert!(prepare_call(dir.path(), &app.id, None, "secret").is_err());
    // A tool the server does not have (another server's name).
    assert!(prepare_call(dir.path(), &app.id, None, "events").is_err());
}

#[test]
fn arguments_must_be_a_small_object() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &["connection:news"]);
    grant(dir.path(), &registry(), (&app.id, 1), "news").unwrap();
    let call = |args: Value| {
        prepare(
            dir.path(),
            &registry(),
            &ConnectionCalls::default(),
            (&app.id, 1),
            None,
            "headlines",
            &args,
        )
    };
    assert!(call(json!("text")).is_err());
    assert!(call(json!({"q": "x".repeat(MAX_ARGUMENTS)})).is_err());
    assert!(call(json!({"q": "rain"})).is_ok());
}

#[test]
fn a_confidential_app_asks_for_every_call() {
    let dir = tempfile::tempdir().unwrap();
    let app = make_app(dir.path(), &["connection:news"]);
    let id: Uuid7 = app.id.parse().unwrap();
    ArtifactStore::local(dir.path())
        .set_classification(&id, Classification::Confidential)
        .unwrap();
    grant(dir.path(), &registry(), (&app.id, 1), "news").unwrap();
    assert!(matches!(
        prepare_call(dir.path(), &app.id, None, "headlines").unwrap(),
        Prepared::Call {
            always_ask: true,
            ..
        }
    ));
}

#[test]
fn thirty_calls_a_minute() {
    let calls = ConnectionCalls::default();
    for _ in 0..PER_MINUTE {
        calls.take("a").unwrap();
    }
    assert!(calls.take("a").is_err());
    assert!(calls.take("b").is_ok(), "each app has its own count");
}

#[test]
fn results_keep_their_shape_or_become_text() {
    let result =
        json!({"content": [{"type": "text", "text": "rain"}], "structuredContent": {"t": 1}});
    assert_eq!(result_of(&result.to_string(), false).unwrap(), result);
    assert_eq!(
        result_of("plain words", true).unwrap(),
        json!({"content": [{"type": "text", "text": "plain words"}], "isError": true})
    );
    assert!(result_of(&"x".repeat(MAX_RESULT + 1), false).is_err());
}
