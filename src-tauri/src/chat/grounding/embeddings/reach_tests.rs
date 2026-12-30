//! What a Qdrant that is not on this computer receives, against a fake Qdrant: nothing with
//! Privado on, never a confidential library's passage, and a record of every copy in the
//! activity log without its content.
//!
//! The fake listens on loopback but is reached as `http://0.0.0.0:<port>`: Linux connects that
//! address to this computer, while the "on this computer" test (loopback or `localhost`) counts it
//! as elsewhere. So a passage the rules let through really arrives, and one they hold back would
//! arrive if they failed: the tests do not pass by accident of an unreachable address.

use std::sync::{Arc, Mutex};

use serde_json::json;

use super::retrieval_tests::{harrier, Fake};
use super::*;

/// Every request the fake Qdrant received: method, path and body.
type Seen = Arc<Mutex<Vec<(String, String, String)>>>;

/// A stand-in Qdrant: collections are missing until made, everything else succeeds, searches
/// find nothing. Returns its address as `0.0.0.0:<port>` and what it saw.
async fn fake_qdrant() -> (String, Seen) {
    let seen: Seen = Arc::new(Mutex::new(Vec::new()));
    let made = Arc::new(Mutex::new(false));
    let (s, m) = (seen.clone(), made.clone());
    let app = axum::Router::new().fallback(
        move |method: axum::http::Method, uri: axum::http::Uri, body: String| {
            let (s, m) = (s.clone(), m.clone());
            async move {
                let path = uri.path().to_string();
                s.lock()
                    .unwrap()
                    .push((method.to_string(), path.clone(), body));
                let collection =
                    path.starts_with("/collections/") && path.matches('/').count() == 2;
                if collection && method == axum::http::Method::PUT {
                    *m.lock().unwrap() = true;
                }
                if collection && method == axum::http::Method::GET && !*m.lock().unwrap() {
                    return (
                        axum::http::StatusCode::NOT_FOUND,
                        axum::Json(json!({ "status": { "error": "missing" } })),
                    );
                }
                (
                    axum::http::StatusCode::OK,
                    axum::Json(json!({ "result": [], "status": "ok" })),
                )
            }
        },
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://0.0.0.0:{port}"), seen)
}

/// Semantic search with harrier (served by `fake`) and Qdrant at `url`, no reranker, and two
/// libraries: "Contratos" (internal) and "Salários" (confidential).
fn setup(dir: &Path, url: &str) -> (String, String) {
    harrier(dir, "");
    let mut settings = load(dir);
    settings.vector_store = "qdrant".into();
    settings.qdrant_url = url.into();
    save(dir, &settings).unwrap();
    let open = libraries::create(dir, "Contratos", "").unwrap();
    libraries::add_text(
        dir,
        &open.id,
        "contrato.txt",
        "Qualquer das partes pode denunciar este acordo com trinta dias de aviso prévio.",
    )
    .unwrap();
    let closed = libraries::create(dir, "Salários", "").unwrap();
    libraries::add_text(
        dir,
        &closed.id,
        "salarios.txt",
        "O salário da Marta é segredo.",
    )
    .unwrap();
    libraries::set_classification(
        dir,
        &closed.id,
        cortex_artifacts::Classification::Confidential,
    )
    .unwrap();
    (open.id, closed.id)
}

fn privado(dir: &Path, on: bool) {
    let mut file = crate::chat::providers::load(dir);
    file.profiles.private = on;
    crate::chat::providers::save(dir, &file).unwrap();
}

/// Everything the fake received, as one text.
fn received(seen: &Seen) -> String {
    seen.lock()
        .unwrap()
        .iter()
        .map(|(m, p, b)| format!("{m} {p} {b}\n"))
        .collect()
}

#[tokio::test]
async fn vector_receipts_block_before_contact() {
    use crate::chat::{at_rest, audit};
    if !audit::isolated("vector_receipts_block_before_contact") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let (url, seen) = fake_qdrant().await;
    let mut settings = load(dir);
    settings.base_url = url.clone();
    settings.rerank_url = url.clone();
    settings.rerank_model = "fake".into();
    settings.qdrant_url = url;
    let reranker = rerank::resolve(&Sidecars, &settings)
        .await
        .unwrap()
        .unwrap();
    for private in [false, true] {
        if private {
            at_rest::hold(dir, at_rest::new_key());
            privado(dir, true);
        }
        let errors = [
            embed(dir, &settings, vec!["discard".into()])
                .await
                .unwrap_err(),
            rerank::order(Some(dir), &reranker, "discard", &["discard"], 1)
                .await
                .unwrap_err(),
            qdrant::check(dir, &settings).await.unwrap_err(),
        ];
        for error in errors {
            assert!(error.to_string().contains(if private {
                "privado-blocked"
            } else {
                "activity log"
            }));
        }
        assert!(seen.lock().unwrap().is_empty());
    }
    let log = audit::entries(dir, None);
    assert_eq!(log.len(), 3);
    assert!(!serde_json::to_string(&log).unwrap().contains("discard"));
}

#[tokio::test]
async fn with_privado_on_no_passage_leaves_for_a_qdrant_elsewhere() {
    if !crate::chat::audit::isolated("with_privado_on_no_passage_leaves_for_a_qdrant_elsewhere") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    crate::chat::at_rest::hold(dir.path(), crate::chat::at_rest::new_key());
    let model = Fake::start(true).await;
    let (url, seen) = fake_qdrant().await;
    setup(dir.path(), &url);
    privado(dir.path(), true);
    let (hits, note) = search_via(&model, dir.path(), &[], "Como cancelo o contrato?", 3).await;
    assert!(
        seen.lock().unwrap().is_empty(),
        "nothing may reach a Qdrant elsewhere with Privado on:\n{}",
        received(&seen)
    );
    assert_eq!(
        note.as_deref(),
        Some(reach::HELD_BACK),
        "a calm note says why"
    );
    assert_eq!(
        hits[0].document, "contrato.txt",
        "searched on this computer"
    );
    assert!(
        crate::chat::audit::entries(dir.path(), None)
            .iter()
            .all(|e| e.tool != "vector_store"),
        "nothing left, so nothing is recorded as sent"
    );

    // The control: the same address with Privado off does receive passages, so the silence
    // above was the rule, not an unreachable server.
    let refused = crate::chat::audit::entries(dir.path(), None);
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].outcome, crate::chat::audit::Outcome::Denied);
    privado(dir.path(), false);
    search_via(&model, dir.path(), &[], "Como cancelo o contrato?", 3).await;
    assert!(
        received(&seen).contains("trinta dias"),
        "{}",
        received(&seen)
    );
}

#[tokio::test]
async fn a_confidential_library_never_reaches_a_qdrant_elsewhere() {
    if !crate::chat::audit::isolated("a_confidential_library_never_reaches_a_qdrant_elsewhere") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let model = Fake::start(true).await;
    let (url, seen) = fake_qdrant().await;
    let (_, closed) = setup(dir.path(), &url);
    let (_, note) = search_via(&model, dir.path(), &[], "synthetic", 4).await;
    assert!(note.unwrap().contains("activity log"));
    assert!(seen.lock().unwrap().is_empty());
    crate::chat::at_rest::hold(dir.path(), crate::chat::at_rest::new_key());
    let (hits, note) = search_via(&model, dir.path(), &[], "Como denunciar o acordo?", 4).await;
    assert!(note.is_none(), "{note:?}");
    let all = received(&seen);
    assert!(
        all.contains("trinta dias"),
        "the internal library is copied: {all}"
    );
    assert!(
        !all.contains("Marta") && !all.contains(&closed),
        "no text and no id of the confidential library: {all}"
    );
    // Its passages are still found, on this computer.
    assert!(hits.iter().any(|p| p.library == "Salários"), "{hits:?}");
    // The copy is in the activity log by host and count, without the text.
    let log = crate::chat::audit::entries(dir.path(), None);
    assert_eq!(log.len(), 2);
    assert_eq!(log[1].tool, "vector_search");
    assert!(crate::chat::audit::verify(dir.path()).ok);
    let sent: Vec<_> = log.iter().filter(|e| e.tool == "vector_store").collect();
    assert_eq!(sent.len(), 1, "{log:?}");
    assert_eq!(sent[0].kind, crate::chat::audit::Kind::Egress);
    assert_eq!(sent[0].arguments, "0.0.0.0");
    assert_eq!(sent[0].messages, Some(1));
    let text = serde_json::to_string(&log).unwrap();
    assert!(
        !text.contains("trinta") && !text.contains("Marta"),
        "{text}"
    );
}

#[tokio::test]
async fn a_library_made_confidential_leaves_the_qdrant_elsewhere() {
    if !crate::chat::audit::isolated("a_library_made_confidential_leaves_the_qdrant_elsewhere") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    crate::chat::at_rest::hold(dir.path(), crate::chat::at_rest::new_key());
    let model = Fake::start(true).await;
    let (url, seen) = fake_qdrant().await;
    let (open, _) = setup(dir.path(), &url);
    search_via(&model, dir.path(), &[], "contrato", 3).await;
    seen.lock().unwrap().clear();
    libraries::set_classification(
        dir.path(),
        &open,
        cortex_artifacts::Classification::Confidential,
    )
    .unwrap();
    search_via(&model, dir.path(), &[], "contrato", 3).await;
    let all = received(&seen);
    let delete = seen
        .lock()
        .unwrap()
        .iter()
        .any(|(m, p, b)| m == "POST" && p.ends_with("/points/delete") && b.contains(&open));
    assert!(delete, "its passages are deleted there: {all}");
    assert!(!all.contains("trinta dias"), "and not sent again: {all}");
    // Only libraries kept here are left, so the question's vector does not go there either.
    assert!(!all.contains("/points/search"), "{all}");
}

#[tokio::test]
async fn a_qdrant_here_gets_every_library_and_no_record() {
    let dir = tempfile::tempdir().unwrap();
    let model = Fake::start(true).await;
    let (url, seen) = fake_qdrant().await;
    let url = url.replace("0.0.0.0", "127.0.0.1");
    setup(dir.path(), &url);
    privado(dir.path(), true);
    let (_, note) = search_via(&model, dir.path(), &[], "Como denunciar o acordo?", 3).await;
    assert!(note.is_none(), "{note:?}");
    let all = received(&seen);
    assert!(
        all.contains("trinta dias") && all.contains("Marta"),
        "{all}"
    );
    assert!(crate::chat::audit::entries(dir.path(), None)
        .iter()
        .all(|e| e.tool != "vector_store"));
}

#[test]
fn the_preview_counts_what_would_be_copied() {
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path(), "");
    let away = reach::preview(dir.path(), "https://x.cloud.qdrant.io");
    assert_eq!(
        (
            away.local,
            away.private,
            away.libraries,
            away.passages,
            away.kept
        ),
        (false, false, 1, 1, 1)
    );
    let here = reach::preview(dir.path(), "http://localhost:6333");
    assert!(crate::chat::audit::entries(dir.path(), None).is_empty());
    assert_eq!((here.local, here.libraries, here.kept), (true, 2, 0));
}

/// `model`'s address as another machine's (see the top of this file).
fn elsewhere(model: &Fake) -> String {
    model.url.replace("127.0.0.1", "0.0.0.0")
}

#[tokio::test]
async fn an_embedding_model_elsewhere_gets_no_confidential_passage() {
    if !crate::chat::audit::isolated("an_embedding_model_elsewhere_gets_no_confidential_passage") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    crate::chat::at_rest::hold(dir.path(), crate::chat::at_rest::new_key());
    let model = Fake::start(false).await;
    let (_, closed) = setup(dir.path(), "");
    let mut settings = load(dir.path());
    settings.base_url = elsewhere(&model);
    save(dir.path(), &settings).unwrap();
    // Indexing on its own, and a search, which indexes first.
    assert_eq!(index(dir.path(), &settings, &[]).await.unwrap(), 1);
    let only = [closed];
    assert_eq!(index(dir.path(), &settings, &only).await.unwrap(), 0);
    let (hits, note) = search_via(&model, dir.path(), &[], "salário Marta", 4).await;
    assert_eq!(note, None);
    assert!(hits.iter().any(|p| p.library == "Salários"), "{hits:?}");
    let sent = model.inputs.lock().unwrap().join("\n");
    assert!(sent.contains("trinta dias"), "{sent}");
    assert!(!sent.contains("segredo"), "{sent}");
    // The same model on this computer reads both.
    settings.base_url = model.url.clone();
    assert_eq!(index(dir.path(), &settings, &[]).await.unwrap(), 1);
    assert!(model.inputs.lock().unwrap().join("\n").contains("segredo"));
}

#[tokio::test]
async fn a_reranker_elsewhere_gets_no_confidential_passage() {
    if !crate::chat::audit::isolated("a_reranker_elsewhere_gets_no_confidential_passage") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    crate::chat::at_rest::hold(dir, crate::chat::at_rest::new_key());
    let model = Fake::start(false).await;
    let (open, _) = setup(dir, "");
    libraries::add_text(dir, &open, "b.txt", "O acordo e o salário base.").unwrap();
    let mut settings = load(dir);
    // Keyword search only: the reranker is asked all the same.
    settings.enabled = false;
    settings.rerank_url = elsewhere(&model);
    settings.rerank_model = "fake".into();
    save(dir, &settings).unwrap();
    let query = "acordo salário Marta";
    let (hits, _) = search_via(&model, dir, &[], query, 4).await;
    assert!(hits.iter().any(|p| p.library == "Salários"), "{hits:?}");
    let sent = format!("{:?}", model.reranks.lock().unwrap());
    assert!(sent.contains("trinta dias"), "{sent}");
    assert!(!sent.contains("segredo"), "{sent}");
}

#[test]
fn confidential_passages_keep_their_places_around_the_reranked_ones() {
    let named = |document: &str| Passage {
        library: "L".into(),
        document: document.into(),
        passage: 0,
        text: document.into(),
        score: 0.0,
    };
    let candidates: Vec<Passage> = ["a", "kept", "b", "c"].map(named).into();
    // Of "a", "b" and "c", the reranker put "c" first and left "a" out.
    let order = vec![(2, 0.9), (1, 0.4)];
    let placed = rerank::apply_around(candidates, &[0, 2, 3], order, 4);
    let names: Vec<&str> = placed.iter().map(|p| p.document.as_str()).collect();
    assert_eq!(names, ["c", "kept", "b", "a"]);
}
