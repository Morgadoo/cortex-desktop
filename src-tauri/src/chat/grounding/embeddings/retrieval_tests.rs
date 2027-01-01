//! Tests of R5.6: the built-in harrier and reranker through the local-server seam, the index's
//! model and width, and the fallbacks, against a fake `llama-server` that returns fixed vectors.

use super::local::{LocalServer, Served};
use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::chat::local_models::{HARRIER, QWEN3_RERANKER};
use futures::future::BoxFuture;
use serde_json::{json, Value};

/// A stand-in `llama-server` for both roles: `/v1/embeddings` maps a text to a fixed vector by
/// its words, `/v1/rerank` scores a document by how often it says `prefer`.
pub(in crate::chat::grounding) struct Fake {
    pub url: String,
    /// Every text embedded, in order.
    pub inputs: Arc<Mutex<Vec<String>>>,
    /// Every rerank request's body.
    pub reranks: Arc<Mutex<Vec<Value>>>,
    pub width: Arc<AtomicUsize>,
    /// Answer with vectors of two widths.
    pub ragged: Arc<AtomicBool>,
    pub prefer: Arc<Mutex<String>>,
    /// Whether the models are "downloaded": the seam answers with this server, or with none.
    pub serves: bool,
}

/// [`search`] with the models served by `local`, for a question that may leave.
pub(in crate::chat::grounding) async fn search_via(
    local: &dyn LocalServer,
    config_dir: &Path,
    only: &[String],
    query: &str,
    k: usize,
) -> (Vec<Passage>, Option<String>) {
    search_kept(local, config_dir, only, (query, &Ask::new(|| false)), k).await
}

/// The meaning of a text, as the fake model sees it: ending an agreement, bread, or else.
fn vector(text: &str, width: usize) -> Vec<f32> {
    let t = text.to_lowercase();
    let mut v = if t.contains("cancel") {
        vec![1.0, 0.0, 0.0]
    } else if t.contains("denunciar") {
        vec![0.9, 0.1, 0.0]
    } else if t.contains("pão") {
        vec![0.0, 1.0, 0.0]
    } else {
        vec![0.0, 0.0, 1.0]
    };
    v.resize(width, 0.0);
    v
}

impl Fake {
    pub(in crate::chat::grounding) async fn start(serves: bool) -> Fake {
        let inputs = Arc::new(Mutex::new(Vec::new()));
        let reranks = Arc::new(Mutex::new(Vec::new()));
        let width = Arc::new(AtomicUsize::new(3));
        let ragged = Arc::new(AtomicBool::new(false));
        let prefer = Arc::new(Mutex::new(String::new()));
        let (i, w, r) = (inputs.clone(), width.clone(), ragged.clone());
        let (rr, p) = (reranks.clone(), prefer.clone());
        let app = axum::Router::new()
            .route(
                "/v1/embeddings",
                axum::routing::post(move |axum::Json(body): axum::Json<Value>| {
                    let (i, w, r) = (i.clone(), w.clone(), r.clone());
                    async move {
                        let texts: Vec<String> = match &body["input"] {
                            Value::String(s) => vec![s.clone()],
                            Value::Array(a) => a
                                .iter()
                                .map(|t| t.as_str().unwrap_or_default().to_string())
                                .collect(),
                            _ => Vec::new(),
                        };
                        i.lock().unwrap().extend(texts.clone());
                        let width = w.load(Ordering::SeqCst);
                        let data: Vec<Value> = texts
                            .iter()
                            .enumerate()
                            .map(|(n, t)| {
                                let wide = if r.load(Ordering::SeqCst) && n == 1 {
                                    width + 1
                                } else {
                                    width
                                };
                                json!({ "object": "embedding", "index": n, "embedding": vector(t, wide) })
                            })
                            .collect();
                        axum::Json(json!({ "object": "list", "data": data, "model": body["model"], "usage": { "prompt_tokens": 1, "total_tokens": 1 } }))
                    }
                }),
            )
            .route(
                "/v1/rerank",
                axum::routing::post(
                    move |headers: axum::http::HeaderMap, axum::Json(body): axum::Json<Value>| {
                        let (rr, p) = (rr.clone(), p.clone());
                        async move {
                            let authorised = headers
                                .get("authorization")
                                .is_some_and(|v| v == "Bearer test-key");
                            rr.lock().unwrap().push(body.clone());
                            if !authorised {
                                return (
                                    axum::http::StatusCode::UNAUTHORIZED,
                                    axum::Json(json!({ "error": "no key" })),
                                );
                            }
                            let prefer = p.lock().unwrap().clone();
                            let results: Vec<Value> = body["documents"]
                                .as_array()
                                .cloned()
                                .unwrap_or_default()
                                .iter()
                                .enumerate()
                                .map(|(n, d)| json!({ "index": n, "relevance_score": d.as_str().unwrap_or("").matches(prefer.as_str()).count() as f64 }))
                                .collect();
                            (
                                axum::http::StatusCode::OK,
                                axum::Json(json!({ "results": results })),
                            )
                        }
                    },
                ),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Fake {
            url: format!("http://{addr}/v1"),
            inputs,
            reranks,
            width,
            ragged,
            prefer,
            serves,
        }
    }
}

impl LocalServer for Fake {
    fn endpoint<'a>(&'a self, _model: &'a str) -> BoxFuture<'a, Result<Option<Served>, ChatError>> {
        Box::pin(async move {
            Ok(self.serves.then(|| Served {
                base_url: self.url.clone(),
                key: "test-key".into(),
            }))
        })
    }
}

/// Semantic search on with the built-in harrier, reranking `rerank`.
pub(in crate::chat::grounding) fn harrier(dir: &Path, rerank: &str) {
    save(
        dir,
        &EmbeddingSettings {
            enabled: true,
            rerank_url: rerank.into(),
            ..EmbeddingSettings::default()
        },
    )
    .unwrap();
}

fn library(dir: &Path) -> String {
    let lib = libraries::create(dir, "Contratos", "").unwrap();
    libraries::add_text(
        dir,
        &lib.id,
        "contrato.txt",
        "Qualquer das partes pode denunciar este acordo com trinta dias de aviso prévio.",
    )
    .unwrap();
    libraries::add_text(
        dir,
        &lib.id,
        "padaria.txt",
        "Pão de fermentação natural cozido ao sábado de manhã.",
    )
    .unwrap();
    lib.id
}

/// Every passage cache on disk: (file name, what it holds).
fn caches(dir: &Path, library: &str) -> Vec<(String, Cached)> {
    let docs = libraries::docs_dir(dir, library).unwrap();
    std::fs::read_dir(docs)
        .unwrap()
        .flatten()
        .filter(|f| f.file_name().to_string_lossy().ends_with(".vec.json"))
        .map(|f| {
            let text = crate::chat::at_rest::read_to_string(f.path()).unwrap();
            (
                f.file_name().to_string_lossy().into_owned(),
                serde_json::from_str(&text).unwrap(),
            )
        })
        .collect()
}

#[test]
fn a_new_install_names_harrier_and_the_qwen_reranker_and_sends_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let s = load(dir.path());
    assert_eq!((s.base_url.as_str(), s.model.as_str()), (BUILTIN, HARRIER));
    assert_eq!(
        (s.rerank_url.as_str(), s.rerank_model.as_str()),
        (BUILTIN, QWEN3_RERANKER)
    );
    assert!(
        !ready(&s),
        "semantic search is off until the user turns it on"
    );
}

#[tokio::test]
async fn a_portuguese_question_is_found_by_meaning() {
    let fake = Fake::start(true).await;
    let dir = tempfile::tempdir().unwrap();
    harrier(dir.path(), "");
    library(dir.path());
    let (found, note) = search_via(&fake, dir.path(), &[], "Como cancelo isto?", 2).await;
    assert_eq!(note, None);
    assert_eq!(
        found[0].document, "contrato.txt",
        "no word in common: {found:?}"
    );
    let inputs = fake.inputs.lock().unwrap().clone();
    let queries: Vec<&String> = inputs
        .iter()
        .filter(|t| t.starts_with("Instruct: "))
        .collect();
    assert_eq!(queries.len(), 1, "{inputs:?}");
    assert!(queries[0].ends_with("\nQuery: Como cancelo isto?"));
    assert!(
        inputs.iter().any(|t| t.starts_with("Qualquer das partes")),
        "passages go as they are: {inputs:?}"
    );
}

#[tokio::test]
async fn the_index_keeps_its_model_and_width_and_a_new_width_rebuilds_it() {
    let fake = Fake::start(true).await;
    let dir = tempfile::tempdir().unwrap();
    harrier(dir.path(), "");
    let lib = library(dir.path());
    search_via(&fake, dir.path(), &[], "Como cancelo isto?", 2).await;
    assert_eq!(
        space::current(dir.path()),
        Some(space::Space {
            model: HARRIER.into(),
            dimension: 3
        })
    );
    let before = caches(dir.path(), &lib);
    assert_eq!(before.len(), 2);
    assert!(before
        .iter()
        .all(|(_, c)| c.model == HARRIER && c.dimension == 3));
    // A project's vectors are part of the index too.
    let projects = super::super::project_search::vectors_dir(dir.path());
    std::fs::create_dir_all(&projects).unwrap();
    std::fs::write(projects.join("p.json"), b"{}").unwrap();

    // The server's model changes under the same name: 5 wide now.
    fake.width.store(5, Ordering::SeqCst);
    let (found, note) = search_via(&fake, dir.path(), &[], "Como cancelo isto?", 2).await;
    assert_eq!(note, None);
    assert_eq!(found[0].document, "contrato.txt");
    assert_eq!(space::dimension_of(dir.path(), HARRIER), Some(5));
    let after = caches(dir.path(), &lib);
    assert_eq!(after.len(), 2);
    assert!(
        after
            .iter()
            .all(|(_, c)| c.dimension == 5 && c.vectors.iter().all(|v| v.len() == 5)),
        "no vector of the old width is left: {after:?}"
    );
    assert!(!projects.join("p.json").exists(), "projects' vectors too");
}

#[test]
fn another_model_clears_every_stored_vector() {
    let dir = tempfile::tempdir().unwrap();
    let lib = library(dir.path());
    let docs = libraries::docs_dir(dir.path(), &lib).unwrap();
    assert!(space::settle(dir.path(), "m1", 3).unwrap(), "first: built");
    write_cache(&docs, "d", "m1", 3, vec![vec![1.0, 0.0, 0.0]]).unwrap();
    assert!(!space::settle(dir.path(), "m1", 3).unwrap(), "same: kept");
    assert!(read_cache(&docs, "d", "m1", 1, 3).is_some());
    assert!(space::settle(dir.path(), "m2", 3).unwrap(), "another model");
    assert!(caches(dir.path(), &lib).is_empty());
    assert_eq!(space::dimension_of(dir.path(), "m2"), Some(3));
    assert_eq!(space::dimension_of(dir.path(), "m1"), None);
}

#[tokio::test]
async fn a_ragged_answer_fails_and_nothing_is_stored() {
    assert!(space::width(&[vec![1.0, 0.0], vec![1.0]]).is_err());
    assert!(space::width(&[]).is_err());
    assert_eq!(space::width(&[vec![1.0, 0.0], vec![0.0, 1.0]]).unwrap(), 2);
    let fake = Fake::start(true).await;
    fake.ragged.store(true, Ordering::SeqCst);
    let dir = tempfile::tempdir().unwrap();
    harrier(dir.path(), "");
    let settings = load(dir.path());
    let err = embed_via(
        Some(dir.path()),
        &fake,
        &settings,
        vec!["um".into(), "dois".into()],
    )
    .await
    .unwrap_err();
    assert!(err.to_string().contains("different widths"), "{err}");
    // The width check stands between the answer and the cache.
    let lib = library(dir.path());
    let docs = libraries::docs_dir(dir.path(), &lib).unwrap();
    space::settle(dir.path(), HARRIER, 3).unwrap();
    write_cache(&docs, "d", HARRIER, 3, vec![vec![1.0, 0.0, 0.0], vec![1.0]]).unwrap();
    assert!(
        read_cache(&docs, "d", HARRIER, 2, 3).is_none(),
        "a ragged cache is never read"
    );
}

#[tokio::test]
async fn harrier_not_downloaded_falls_back_to_keywords_and_says_so() {
    let fake = Fake::start(false).await;
    let dir = tempfile::tempdir().unwrap();
    harrier(dir.path(), "");
    library(dir.path());
    let (found, note) = search_via(&fake, dir.path(), &[], "denunciar acordo", 2).await;
    assert!(note.is_some_and(|n| n.contains("Download")));
    assert_eq!(found[0].document, "contrato.txt");
    assert!(fake.inputs.lock().unwrap().is_empty());
}

/// Three passages that all say "contrato", the last one about the notice.
fn three_contracts(dir: &Path) {
    let lib = libraries::create(dir, "Contratos", "").unwrap();
    for (name, text) in [
        ("a.txt", "O contrato de arrendamento é de um ano."),
        ("b.txt", "O contrato inclui a água e a luz."),
        ("c.txt", "O contrato acaba com aviso prévio de trinta dias."),
    ] {
        libraries::add_text(dir, &lib.id, name, text).unwrap();
    }
}

#[tokio::test]
async fn the_built_in_reranker_orders_the_results_with_jinas_shape() {
    let fake = Fake::start(true).await;
    *fake.prefer.lock().unwrap() = "aviso".into();
    let dir = tempfile::tempdir().unwrap();
    // Keyword search only, then the built-in reranker.
    save(dir.path(), &EmbeddingSettings::default()).unwrap();
    three_contracts(dir.path());
    let (found, note) = search_via(&fake, dir.path(), &[], "contrato", 3).await;
    assert_eq!(note, None);
    assert_eq!(found[0].document, "c.txt", "{found:?}");
    let bodies = fake.reranks.lock().unwrap().clone();
    assert_eq!(bodies.len(), 1);
    assert_eq!(bodies[0]["model"], QWEN3_RERANKER);
    assert_eq!(bodies[0]["query"], "contrato");
    assert_eq!(bodies[0]["documents"].as_array().unwrap().len(), 3);
    assert!(
        bodies[0].get("texts").is_none(),
        "llama.cpp picks its format by the key: Jina's only"
    );
}

#[tokio::test]
async fn without_a_reranker_the_search_order_stands_and_nothing_is_said() {
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &EmbeddingSettings::default()).unwrap();
    three_contracts(dir.path());
    let plain = libraries::search(dir.path(), &[], "contrato", 3);
    let fake = Fake::start(false).await;
    let (found, note) = search_via(&fake, dir.path(), &[], "contrato", 3).await;
    assert_eq!(note, None);
    let docs = |p: &[Passage]| p.iter().map(|p| p.document.clone()).collect::<Vec<_>>();
    assert_eq!(docs(&found), docs(&plain));
    assert!(fake.reranks.lock().unwrap().is_empty());
    // Through the app's own seam, with no models folder: the same.
    let (found, note) = search_via(&Sidecars, dir.path(), &[], "contrato", 3).await;
    assert_eq!((docs(&found), note), (docs(&plain), None));
}

#[test]
fn the_built_in_models_count_as_this_computer_and_harrier_queries_get_their_instruction() {
    use super::local::{on_this_computer, query_text};
    assert!(on_this_computer(BUILTIN));
    assert!(on_this_computer("http://127.0.0.1:8080/v1"));
    assert!(!on_this_computer("https://api.jina.ai/v1"));
    assert!(query_text(HARRIER, "olá").starts_with("Instruct: "));
    assert!(query_text("my-harrier-q8", "olá").ends_with("Query: olá"));
    assert_eq!(query_text("nomic-embed-text", "olá"), "olá");
}
