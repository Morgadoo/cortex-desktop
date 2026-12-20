//! "Rápido (vetores)" (R5.13): the nearest-centroid answer and its gap rule, which questions it
//! never answers, that only sums are stored, that the held-out set is not among the seeds, and
//! that nothing is asked off this computer (Privado).

use super::super::local::{pick, Api, LocalEndpoint};
use super::super::routing::{Escalate, Mode, Sensitive};
use super::super::Choice;
use super::*;
use crate::chat::local_models::device::DecisorModel;
use cortex_kernel::approval::RiskLevel;

use std::sync::{Arc, Mutex};

use axum::extract::State as AxumState;
use axum::routing::post;
use axum::{Json, Router};

/// Every text the fake embedding server was asked for.
type Asked = Arc<Mutex<Vec<String>>>;

/// A fake `llama-server` serving embeddings: a text's vector is [1, its length / 100].
async fn fake_harrier() -> (Embedder, Asked) {
    async fn embeddings(
        AxumState(asked): AxumState<Asked>,
        Json(body): Json<Value>,
    ) -> Json<Value> {
        let text = body["input"][0].as_str().unwrap_or_default().to_string();
        let v = json!([1.0, text.chars().count() as f64 / 100.0]);
        asked.lock().unwrap().push(text);
        Json(json!({ "data": [{ "index": 0, "embedding": v }] }))
    }
    let asked: Asked = Arc::new(Mutex::new(Vec::new()));
    let app = Router::new()
        .route("/v1/embeddings", post(embeddings))
        .with_state(asked.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let embedder = Embedder {
        base_url: format!("http://{addr}"),
        key: Some("k".into()),
        model: "harrier-test".into(),
    };
    (embedder, asked)
}

fn two_options() -> Sums {
    let mut sums = Sums::new("m");
    sums.add("escalate", "answer", &[1.0, 0.0, 0.0]);
    sums.add("escalate", "escalate", &[0.0, 1.0, 0.0]);
    sums
}

#[test]
fn the_nearest_centroid_answers_only_when_clearly_nearest() {
    let sums = two_options();
    let q = Escalate::question();
    let g = sums
        .guess(&q, &[0.9, 0.1, 0.0])
        .expect("clearly nearer to answer");
    assert!((g.probabilities.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    assert!(g.probabilities[0] >= q.threshold, "{:?}", g.probabilities);
    // Equally near both: no answer, so the generative reader decides.
    assert_eq!(sums.guess(&q, &[1.0, 1.0, 0.0]), None);
    // An option without vectors, or vectors of another width: no answer.
    let mut one = Sums::new("m");
    one.add("escalate", "answer", &[1.0, 0.0, 0.0]);
    assert_eq!(one.guess(&q, &[1.0, 0.0, 0.0]), None);
    assert_eq!(sums.guess(&q, &[1.0, 0.0]), None);
}

#[test]
fn at_the_minimum_gap_the_answer_reaches_the_routing_thresholds() {
    // Three options, the second and third equally near: the worst case for the top probability.
    let mut sums = Sums::new("m");
    sums.add("mode", "fast", &[1.0, 0.0, 0.0]);
    sums.add("mode", "balanced", &[0.0, 1.0, 0.0]);
    sums.add("mode", "smart", &[0.0, 0.0, 1.0]);
    // A unit vector with cosines (b + g, b, b): 3b² + 2gb + g² − 1 = 0.
    let at = |g: f64| {
        let b = (-2.0 * g + (4.0 * g * g - 12.0 * (g * g - 1.0)).sqrt()) / 6.0;
        [(b + g) as f32, b as f32, b as f32]
    };
    let q = Mode::question();
    let g = sums
        .guess(&q, &at(MIN_GAP + 1e-4))
        .expect("just above the gap");
    assert!(
        g.probabilities[0] >= Mode::THRESHOLD,
        "{:?}",
        g.probabilities
    );
    assert!(
        g.probabilities[0] >= Escalate::THRESHOLD,
        "{:?}",
        g.probabilities
    );
    assert_eq!(sums.guess(&q, &at(MIN_GAP - 1e-3)), None, "just below");
}

#[test]
fn the_seeds_are_the_r5_11_routing_cases_and_never_the_held_out_set() {
    let seeds = seeds();
    assert!(seeds.len() >= 30, "{}", seeds.len());
    assert!(seeds
        .iter()
        .all(|(q, _, _)| QUESTIONS.contains(&q.as_str())));
    let held: Value = serde_json::from_str(include_str!("../testset-heldout.json")).unwrap();
    for case in held["cases"].as_array().unwrap() {
        let state = case["state"].as_str().unwrap();
        assert!(seeds.iter().all(|(_, _, s)| s != state), "{state}");
    }
    // Every option of each routing question has a seed.
    for q in [Mode::question(), Escalate::question()] {
        for o in &q.options {
            assert!(seeds
                .iter()
                .any(|(id, label, _)| *id == q.id && *label == o.name));
        }
    }
}

#[tokio::test]
async fn personal_data_and_risk_never_come_here() {
    let (embedder, asked) = fake_harrier().await;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("models");
    seed(&root, &embedder).await.unwrap();
    let before = asked.lock().unwrap().len();
    for q in [Sensitive::question(), RiskLevel::question()] {
        assert_eq!(
            guess(&root, &embedder, &State::text("O meu NIF é 123"), &q).await,
            None
        );
    }
    assert_eq!(
        asked.lock().unwrap().len(),
        before,
        "nothing was embedded for them"
    );
}

#[tokio::test]
async fn only_sums_are_stored_never_the_text() {
    let (embedder, asked) = fake_harrier().await;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("models");
    // Not seeded: no answer, and nothing asked.
    let q = Mode::question();
    assert_eq!(guess(&root, &embedder, &State::text("Olá"), &q).await, None);
    assert!(asked.lock().unwrap().is_empty());

    let sums = seed(&root, &embedder).await.unwrap();
    assert_eq!(asked.lock().unwrap().len(), seeds().len());
    let n = |s: &Sums| s.questions["mode"]["smart"].n;
    let secret = "A reunião sobre o despedimento do Rui é amanhã às 9h";
    learn(&root, &embedder, "mode", "smart", secret)
        .await
        .unwrap();
    let after = load(&root, "harrier-test").unwrap();
    assert_eq!(n(&after), n(&sums) + 1);
    let file = std::fs::read_to_string(path(&root)).unwrap();
    assert!(
        !file.contains("despedimento") && !file.contains("Rui"),
        "no text in the file"
    );
    for (_, _, state) in seeds() {
        assert!(!file.contains(&state), "no seed text either");
    }
    // Another embedding model's sums are not used.
    assert_eq!(load(&root, "another-model"), None);
    // A question the reader does not answer learns nothing.
    learn(&root, &embedder, "sensitive", "yes", secret)
        .await
        .unwrap();
    assert!(!load(&root, "harrier-test")
        .unwrap()
        .questions
        .contains_key("sensitive"));
}

#[tokio::test]
async fn nothing_is_asked_off_this_computer() {
    let (embedder, asked) = fake_harrier().await;
    let port = embedder.base_url.rsplit(':').next().unwrap().to_string();
    let away = Embedder {
        base_url: format!("http://127.0.0.1.nip.invalid:{port}"),
        ..embedder.clone()
    };
    assert!(away.embed("O meu IBAN é PT50…").await.is_err());
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("models");
    assert!(seed(&root, &away).await.is_err());
    // Seeded through this computer, then asked through another address: no answer, no request.
    seed(&root, &embedder).await.unwrap();
    let before = asked.lock().unwrap().len();
    let mut far = away.clone();
    far.model = embedder.model.clone();
    assert_eq!(
        guess(&root, &far, &State::text("Olá"), &Mode::question()).await,
        None
    );
    assert_eq!(asked.lock().unwrap().len(), before);
}

#[test]
fn the_vectors_choice_reads_with_the_generative_model_and_never_starts_laya() {
    let at = |url: &str, api| LocalEndpoint {
        base_url: url.into(),
        key: None,
        model: "m".into(),
        api,
    };
    let mut asked_laya = false;
    let got = pick(
        DecisorModel::Vectors,
        |_| {
            asked_laya = true;
            Some(at("http://127.0.0.1:1", Api::SystemOne))
        },
        || Some(at("http://127.0.0.1:2/v1", Api::Grammar)),
    );
    assert_eq!(got.map(|e| e.api), Some(Api::Grammar));
    assert!(!asked_laya);
}
