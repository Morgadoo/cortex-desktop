use super::calibration::{self, Automation, Labelled};
use super::cloud::CloudModel;
use super::heuristics::Effort;
use super::local::LocalEndpoint;
use super::*;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use async_trait::async_trait;
use axum::extract::State as AxumState;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{json, Value};

// ---- fakes -------------------------------------------------------------------------------

/// What the fake llama-server answers.
#[derive(Clone)]
pub(super) struct Fake {
    /// The first token's alternatives: (id, text, probability).
    pub(super) top: Vec<(u64, &'static str, f64)>,
    /// Whether alternatives carry their token id.
    pub(super) ids: bool,
    /// Whether `/tokenize` exists.
    pub(super) tokenize: bool,
    /// Whether option numbers past 1 take two tokens.
    pub(super) multi_token_from_2: bool,
}

impl Default for Fake {
    fn default() -> Self {
        Fake {
            top: vec![(500, "0", 0.9), (501, "1", 0.05)],
            ids: true,
            tokenize: true,
            multi_token_from_2: false,
        }
    }
}

/// Every request the fake got: path, body, `Authorization` header.
pub(super) type Requests = Arc<Mutex<Vec<(String, Value, Option<String>)>>>;

#[derive(Clone)]
struct Served {
    fake: Fake,
    requests: Requests,
}

fn remember(s: &Served, path: &str, headers: &HeaderMap, body: &Value) {
    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    s.requests
        .lock()
        .unwrap()
        .push((path.into(), body.clone(), auth));
}

async fn tokenize(
    AxumState(s): AxumState<Served>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    remember(&s, "/tokenize", &headers, &body);
    if !s.fake.tokenize {
        return Err(StatusCode::NOT_FOUND);
    }
    let text = body["content"].as_str().unwrap_or_default();
    // "answer=" is two tokens; each number one more, from id 500 (or two past 1).
    let mut tokens = vec![json!(10), json!(11)];
    if let Some(n) = text.strip_prefix("answer=").filter(|n| !n.is_empty()) {
        let n: u64 = n.parse().unwrap();
        tokens.push(json!(500 + n));
        if s.fake.multi_token_from_2 && n >= 2 {
            tokens.push(json!(7));
        }
    }
    Ok(Json(json!({ "tokens": tokens })))
}

async fn chat(
    AxumState(s): AxumState<Served>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    remember(&s, "/v1/chat/completions", &headers, &body);
    let top: Vec<Value> = s
        .fake
        .top
        .iter()
        .map(|(id, token, p)| {
            let mut entry = json!({ "token": token, "logprob": p.ln(), "bytes": [] });
            if s.fake.ids {
                entry["id"] = json!(id);
            }
            entry
        })
        .collect();
    let mut first = top[0].clone();
    first["top_logprobs"] = Value::Array(top);
    Json(json!({
        "object": "chat.completion",
        "choices": [{ "index": 0, "finish_reason": "length",
            "message": { "role": "assistant", "content": "0" },
            "logprobs": { "content": [first] } }]
    }))
}

/// A fake llama-server on a free port, and the requests it got.
pub(super) async fn fake_llama(fake: Fake) -> (LocalEndpoint, Requests) {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let app = Router::new()
        .route("/tokenize", post(tokenize))
        .route("/v1/chat/completions", post(chat))
        .with_state(Served {
            fake,
            requests: requests.clone(),
        });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let endpoint = LocalEndpoint {
        base_url: format!("http://{addr}/v1"),
        key: Some("per-start-key".into()),
        model: "qwen3.5-4b".into(),
        api: local::Api::Grammar,
    };
    (endpoint, requests)
}

/// No server listens there.
pub(super) fn nowhere() -> LocalEndpoint {
    LocalEndpoint {
        base_url: "http://127.0.0.1:9".into(),
        key: None,
        model: "none".into(),
        api: local::Api::Grammar,
    }
}

struct FakeCloud {
    reply: String,
    calls: AtomicUsize,
}

impl FakeCloud {
    fn new(reply: &str) -> Arc<Self> {
        Arc::new(FakeCloud {
            reply: reply.into(),
            calls: AtomicUsize::new(0),
        })
    }
    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl CloudModel for FakeCloud {
    async fn ask(&self, prompt: String) -> Result<String, crate::chat::error::ChatError> {
        assert!(
            prompt.contains("JSON object"),
            "the cloud is asked for JSON"
        );
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.reply.clone())
    }
}

fn question(id: &str, options: &[&str], threshold: f64) -> Question {
    Question {
        id: id.into(),
        text: format!("Which {id}?"),
        options: options
            .iter()
            .map(|o| Opt {
                name: (*o).into(),
                description: String::new(),
            })
            .collect(),
        threshold,
        heuristic: None,
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

// ---- tiers and thresholds ----------------------------------------------------------------

#[tokio::test]
async fn a_confident_heuristic_answers_alone() {
    let (endpoint, requests) = fake_llama(Fake::default()).await;
    let cloud = FakeCloud::new(r#"{"0": 0.5, "1": 0.5}"#);
    let decisor = Decisor::new()
        .with_local(Arc::new(endpoint))
        .with_cloud(cloud.clone());
    let answer: Answer<Effort> = decisor
        .ask(&State::text("Fix this:\n```rust\nfn main() {}\n```"))
        .await;
    assert_eq!(answer.choice, Effort::Strong);
    assert_eq!(answer.tier, Tier::Heuristic);
    assert!(answer.confident && answer.may_act);
    assert_eq!(answer.reason, "code in the message");
    assert!(requests.lock().unwrap().is_empty(), "no local request");
    assert_eq!(cloud.calls(), 0, "no cloud request");
}

#[tokio::test]
async fn low_confidence_falls_through_to_the_local_model() {
    let (endpoint, _) = fake_llama(Fake {
        top: vec![(501, "1", 0.95), (500, "0", 0.04)],
        ..Fake::default()
    })
    .await;
    let cloud = FakeCloud::new(r#"{"0": 0.5, "1": 0.5}"#);
    let decisor = Decisor::new()
        .with_local(Arc::new(endpoint))
        .with_cloud(cloud.clone());
    // "A quick message" is only 60% fast: below Effort's 0.75.
    let answer: Answer<Effort> = decisor.ask(&State::text("hello there")).await;
    assert_eq!(answer.tier, Tier::Local);
    assert_eq!(answer.choice, Effort::Strong);
    assert!(answer.confident);
    assert!(answer.reason.contains("local model"), "{}", answer.reason);
    assert_eq!(cloud.calls(), 0);
}

#[tokio::test]
async fn without_a_local_server_the_cloud_answers() {
    let cloud = FakeCloud::new("Sure: {\"0\": 0.1, \"1\": 0.9}");
    let decisor = Decisor::new()
        .with_local(Arc::new(nowhere()))
        .with_cloud(cloud.clone());
    let answer: Answer<Effort> = decisor.ask(&State::text("hello there")).await;
    assert_eq!(answer.tier, Tier::Cloud);
    assert_eq!(answer.choice, Effort::Strong);
    assert!(close(answer.probabilities[1].1, 0.9));
    assert_eq!(cloud.calls(), 1);
}

#[tokio::test]
async fn with_no_confident_tier_the_best_answer_is_returned_unsure() {
    // No cloud model: nothing may leave the computer, and none does.
    let decisor = Decisor::new().with_local(Arc::new(nowhere()));
    let answer: Answer<Effort> = decisor.ask(&State::text("hello there")).await;
    assert_eq!(answer.tier, Tier::Heuristic);
    assert_eq!(answer.choice, Effort::Fast);
    assert!(!answer.confident && !answer.may_act);

    // An unreadable cloud reply is no answer either.
    let cloud = FakeCloud::new("I think the first one.");
    let decisor = Decisor::new().with_cloud(cloud.clone());
    let decisions = decisor
        .decide(
            &State::text("x"),
            &[question("colour", &["red", "blue"], 0.7)],
        )
        .await;
    assert_eq!(cloud.calls(), 1);
    assert_eq!(decisions[0].tier, Tier::None);
    assert_eq!(decisions[0].probabilities, vec![0.5, 0.5]);
    assert!(!decisions[0].confident);
}

#[tokio::test]
async fn several_questions_are_answered_in_order() {
    let cloud = FakeCloud::new(r#"{"0": 0.2, "1": 0.1, "2": 0.7}"#);
    let decisor = Decisor::new().with_cloud(cloud);
    let questions = [
        question("first", &["a", "b", "c"], 0.6),
        question("second", &["x", "y", "z"], 0.8),
    ];
    let decisions = decisor.decide(&State::text("state"), &questions).await;
    assert_eq!(decisions.len(), 2);
    assert_eq!(decisions[0].question, "first");
    assert_eq!(decisions[0].chosen_name(), "c");
    assert!(decisions[0].confident);
    assert_eq!(decisions[1].question, "second");
    assert!(!decisions[1].confident, "0.7 is below 0.8");
    let map = decisions[0].by_option();
    assert!(close(map["c"], 0.7) && close(map.values().sum::<f64>(), 1.0));
}

// ---- the local tier on llama-server ------------------------------------------------------

#[tokio::test]
async fn local_probabilities_are_read_by_token_id_masked_and_renormalised() {
    let (endpoint, requests) = fake_llama(Fake {
        // A decoy whose text is "1" but is not the option's token, and a formatting token.
        top: vec![
            (999, "1", 0.20),
            (500, "0", 0.40),
            (501, " 1", 0.20),
            (502, "2", 0.10),
            (13, "\n", 0.05),
        ],
        ..Fake::default()
    })
    .await;
    let decisor = Decisor::new().with_local(Arc::new(endpoint));
    let q = question("pick", &["a", "b", "c"], 0.5);
    let d = &decisor
        .decide(&State::text("the state"), std::slice::from_ref(&q))
        .await[0];
    assert_eq!(d.tier, Tier::Local);
    // 0.4, 0.2, 0.1 over their sum 0.7; the decoy and the newline do not count.
    assert!(close(d.probabilities[0], 0.4 / 0.7));
    assert!(close(d.probabilities[1], 0.2 / 0.7));
    assert!(close(d.probabilities[2], 0.1 / 0.7));

    let requests = requests.lock().unwrap().clone();
    let tokenized: Vec<&str> = requests
        .iter()
        .filter(|(path, ..)| path == "/tokenize")
        .map(|(_, body, _)| body["content"].as_str().unwrap())
        .collect();
    assert_eq!(tokenized, ["answer=", "answer=0", "answer=1", "answer=2"]);
    let (_, body, auth) = requests
        .iter()
        .find(|(path, ..)| path == "/v1/chat/completions")
        .unwrap();
    assert_eq!(auth.as_deref(), Some("Bearer per-start-key"));
    assert_eq!(body["grammar"], r#"root ::= "0" | "1" | "2""#);
    assert_eq!(body["max_tokens"], 1);
    assert_eq!(body["logprobs"], true);
    let messages = body["messages"].as_array().unwrap();
    assert_eq!(messages.last().unwrap()["role"], "assistant");
    assert_eq!(messages.last().unwrap()["content"], "answer=");
    let user = messages[1]["content"].as_str().unwrap();
    assert!(
        user.find("Which pick?").unwrap() < user.find("the state").unwrap(),
        "the question comes before the state"
    );
    assert!(user.contains(r#""number":2"#));

    // The ids are kept: a second decision does not tokenize again.
    let (endpoint, requests) = fake_llama(Fake::default()).await;
    let decisor = Decisor::new().with_local(Arc::new(endpoint));
    let q = question("pick", &["a", "b"], 0.5);
    decisor
        .decide(&State::text("one"), std::slice::from_ref(&q))
        .await;
    decisor.decide(&State::text("two"), &[q]).await;
    let tokenized = requests
        .lock()
        .unwrap()
        .iter()
        .filter(|(path, ..)| path == "/tokenize")
        .count();
    assert_eq!(tokenized, 3);
}

#[tokio::test]
async fn unreliable_local_reads_fall_through() {
    let q = question("pick", &["a", "b", "c"], 0.5);
    let cases = [
        // Formatting holds most of the probability.
        Fake {
            top: vec![(13, "\n", 0.8), (500, "0", 0.1), (501, "1", 0.1)],
            ..Fake::default()
        },
        // No token ids: matching by text is not trusted.
        Fake {
            ids: false,
            ..Fake::default()
        },
        // No tokenizer to ask.
        Fake {
            tokenize: false,
            ..Fake::default()
        },
        // "2" is not one token on this model.
        Fake {
            multi_token_from_2: true,
            ..Fake::default()
        },
    ];
    for fake in cases {
        let (endpoint, _) = fake_llama(fake).await;
        let cloud = FakeCloud::new(r#"{"0": 0.9, "1": 0.05, "2": 0.05}"#);
        let decisor = Decisor::new()
            .with_local(Arc::new(endpoint))
            .with_cloud(cloud.clone());
        let d = &decisor
            .decide(&State::text("s"), std::slice::from_ref(&q))
            .await[0];
        assert_eq!(d.tier, Tier::Cloud);
        assert_eq!(cloud.calls(), 1);
    }
}

#[test]
fn the_cloud_reply_is_read_leniently_but_safely() {
    assert_eq!(
        cloud::parse(r#"{"0": 1, "1": 3}"#, 2),
        Some(vec![0.25, 0.75])
    );
    assert_eq!(cloud::parse(r#"{"1": 1}"#, 3), Some(vec![0.0, 1.0, 0.0]));
    assert_eq!(
        cloud::parse(r#"{"0": -1, "1": 1}"#, 2),
        Some(vec![0.0, 1.0])
    );
    assert_eq!(cloud::parse(r#"{"7": 1}"#, 2), None);
    assert_eq!(cloud::parse("no", 2), None);
    assert_eq!(cloud::model_reference("openai"), "openai/claude-haiku-5-5");
}

// ---- calibration -------------------------------------------------------------------------

/// A small deterministic generator, so the synthetic data is the same every run.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn labelled(raw: Vec<f64>, label: usize) -> Labelled {
    Labelled {
        tier: Tier::Local,
        question: "q".into(),
        options: vec!["a".into(), "b".into()],
        raw,
        label,
    }
}

#[test]
fn an_overconfident_model_is_cooled_to_its_accuracy() {
    let mut rng = Lcg(7);
    let data: Vec<Labelled> = (0..400)
        .map(|_| {
            let says_a = rng.next() < 0.5;
            let right = rng.next() < 0.7;
            let raw = if says_a {
                vec![0.99, 0.01]
            } else {
                vec![0.01, 0.99]
            };
            let chosen = usize::from(!says_a);
            labelled(raw, if right { chosen } else { 1 - chosen })
        })
        .collect();
    let fitted = calibration::fit(&data);
    let t = fitted.temperatures["local/2"];
    assert!(t > 1.0, "T = {t}");
    // The temperature alone (the bias is the next test's): close to how often it was right,
    // a little above it because a few hundred labels only pull T part of the way from 1.
    let accuracy =
        data.iter().filter(|l| argmax(&l.raw) == l.label).count() as f64 / data.len() as f64;
    let corrected = calibration::correct(&[0.99, 0.01], t, &[]);
    assert!(
        (corrected[0] - accuracy).abs() < 0.05,
        "{corrected:?} vs {accuracy}"
    );
}

#[test]
fn a_favoured_option_gets_a_lower_bias() {
    let mut rng = Lcg(11);
    // The model always leans to "a"; the right answer is "b" 60% of the time.
    let data: Vec<Labelled> = (0..300)
        .map(|_| labelled(vec![0.7, 0.3], usize::from(rng.next() < 0.6)))
        .collect();
    let fitted = calibration::fit(&data);
    let bias = &fitted.biases["local/q"];
    assert!(bias["a"] < 0.0 && bias["b"] > 0.0, "{bias:?}");
    let q = question("q", &["a", "b"], 0.5);
    let corrected = fitted.apply(Tier::Local, &q, &[0.7, 0.3]);
    assert!(
        corrected[1] > corrected[0],
        "the bias changes the answer: {corrected:?}"
    );

    // Too few labels: no bias.
    assert!(calibration::fit(&data[..5]).biases.is_empty());
}

#[test]
fn the_automation_threshold_bounds_the_error() {
    assert!((calibration::binomial_cdf(0, 45, 0.05) - 0.95f64.powi(45)).abs() < 1e-12);
    assert_eq!(calibration::binomial_cdf(5, 5, 0.3), 1.0);

    // Too few labels to test anything: the question's own threshold stays.
    let few: Vec<(f64, bool)> = (0..20).map(|_| (0.99, true)).collect();
    assert_eq!(calibration::automation_threshold(&few), None);

    // Right above 0.8, wrong half the time below: the threshold lands at 0.8 or above.
    let answers: Vec<(f64, bool)> = (0..400)
        .map(|i| {
            let p = 0.5 + 0.5 * f64::from(i) / 400.0;
            (p, p >= 0.8 || i % 2 == 0)
        })
        .collect();
    let Some(Automation::At(t)) = calibration::automation_threshold(&answers) else {
        panic!("a threshold was expected");
    };
    assert!((0.78..0.95).contains(&t), "t = {t}");
    let automated: Vec<_> = answers.iter().filter(|(p, _)| *p >= t).collect();
    let wrong = automated.iter().filter(|(_, ok)| !ok).count();
    assert!(wrong as f64 / automated.len() as f64 <= 0.05);

    // Wrong too often even at the top: never act alone.
    let bad: Vec<(f64, bool)> = (0..100).map(|i| (0.99, i % 3 != 0)).collect();
    assert_eq!(
        calibration::automation_threshold(&bad),
        Some(Automation::Never)
    );
    let mut never = calibration::Calibration::default();
    never.automation.insert("q".into(), Automation::Never);
    assert!(!never.may_act("q", 0.999));
    assert!(
        never.may_act("other", 0.5),
        "unfitted questions use their own threshold"
    );
}

// ---- the log -----------------------------------------------------------------------------

#[tokio::test]
async fn decisions_and_corrections_are_logged_without_the_state() {
    let dir = tempfile::tempdir().unwrap();
    let cloud = FakeCloud::new(r#"{"0": 0.9, "1": 0.1}"#);
    let decisor = Decisor::new().with_cloud(cloud).recording_to(dir.path());
    // Letters only: digits could turn up by chance in the log's ids and timestamps.
    let secret = "my bank PIN is quokka-zebra";
    let q = question("colour", &["red", "blue"], 0.7);
    let d = decisor.decide(&State::text(secret), &[q]).await.remove(0);
    let id = d.log_id.clone().expect("recorded");

    let kind = log::label(dir.path(), &id, "blue").unwrap();
    assert_eq!(kind, log::LabelKind::Corrected);
    assert!(log::label(dir.path(), &id, "green").is_err());
    assert!(log::label(dir.path(), "nope", "red").is_err());

    let saved = log::load(dir.path());
    assert_eq!(saved.entries.len(), 1);
    let entry = &saved.entries[0];
    assert_eq!(entry.id, id);
    assert_eq!(entry.tier, Tier::Cloud);
    assert_eq!(entry.chosen, "red");
    assert_eq!(entry.raw, vec![0.9, 0.1]);
    assert_eq!(entry.label.as_ref().unwrap().option, "blue");
    assert_eq!(
        entry.state_sha256,
        crate::chat::page_reads::sha256_hex(secret)
    );

    let file = std::fs::read_to_string(dir.path().join("chat/decisor-log.json")).unwrap();
    assert!(
        !file.contains("quokka-zebra"),
        "the state's text is not kept"
    );
}

#[tokio::test]
async fn a_refit_changes_what_the_next_decision_says() {
    let dir = tempfile::tempdir().unwrap();
    let cloud = FakeCloud::new(r#"{"0": 0.99, "1": 0.01}"#);
    let decisor = Decisor::new().with_cloud(cloud).recording_to(dir.path());
    let q = question("q", &["a", "b"], 0.5);
    // The cloud says "a" at 99% and is right 6 times in 10.
    for i in 0..60 {
        let d = decisor
            .decide(&State::text("s"), std::slice::from_ref(&q))
            .await
            .remove(0);
        let right = if i % 10 < 6 { "a" } else { "b" };
        log::label(dir.path(), d.log_id.as_deref().unwrap(), right).unwrap();
    }
    let fitted = log::refit(dir.path()).unwrap();
    assert!(fitted.temperatures["cloud/2"] > 1.0);
    assert_eq!(
        log::calibration(dir.path()),
        fitted,
        "saved for the next ones"
    );

    let d = decisor.decide(&State::text("s"), &[q]).await.remove(0);
    assert!(d.probabilities[0] < 0.9, "{:?}", d.probabilities);
    assert_eq!(
        d.raw,
        vec![0.99, 0.01],
        "the raw answer is kept for later fits"
    );
}

#[tokio::test]
async fn the_sidecar_source_never_starts_a_server() {
    use super::local::LocalSource;
    // No built-in model is being served in tests: the tier is unavailable, nothing starts.
    assert_eq!(local::SidecarSource.endpoint().await, None);
    assert_eq!(crate::chat::local_models::serving(), None);
}

mod baselines;
mod laya;
mod measure;

/// Privado turned on after the client was made: nothing is asked, and no request is recorded.
#[tokio::test]
async fn the_cloud_tier_asks_nothing_once_privado_is_on() {
    use crate::chat::audit;
    use rig_core::test_utils::{MockCompletionModel, MockTurn};
    for private in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        crate::chat::egress::set_private(dir.path(), private);
        let model = MockCompletionModel::from_turns([MockTurn::text("{}")]);
        let recorded = cloud::Recorded {
            model: model.clone().erase(),
            reference: cloud::model_reference("anthropic"),
            config_dir: dir.path().into(),
            conversation: "chat-1".into(),
        };
        assert_eq!(recorded.ask("Which?".into()).await.is_err(), private);
        let log = audit::entries(dir.path(), None);
        let left = log.iter().filter(|e| e.kind == audit::Kind::Egress);
        let asked = usize::from(!private);
        assert_eq!((model.requests().len(), left.count()), (asked, asked));
    }
}
