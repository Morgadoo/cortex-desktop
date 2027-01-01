//! Tests of the retrieval self-test: pairs, arithmetic, staying on this computer, and the
//! project's own reports as a fixture (the developer test a model change is checked against).

use super::pairs::{clean, outline, telling, Set, MIN_WORDS};
use super::score::{auc, eight_bit, first_right, scores, top_third};
use super::*;
use crate::chat::embeddings::retrieval_tests::{harrier, Fake};

fn words(n: usize) -> String {
    (0..n)
        .map(|i| format!("palavra{i}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn headings_are_cut_out_and_code_is_not_a_heading() {
    let text = "Intro line\n\n# Como instalar o Cortex\nCorpo um.\n```\n# not a heading\n```\n\nRegras de faturação\n---\nCorpo dois.\n";
    let o = outline(text);
    assert!(!o.body.contains("Como instalar"), "{}", o.body);
    assert!(!o.body.contains("Regras de faturação"));
    assert!(o.body.contains("# not a heading"), "a code line stays text");
    let headings: Vec<&str> = o.sections.iter().map(|s| s.heading.as_str()).collect();
    assert_eq!(headings, ["Como instalar o Cortex", "Regras de faturação"]);
    let first = &o.sections[0];
    let body: String = o
        .body
        .chars()
        .skip(first.start)
        .take(first.end - first.start)
        .collect();
    assert!(body.starts_with("Corpo um."), "{body}");
    assert!(body.contains("# not a heading") && !body.contains("Corpo dois"));
}

#[test]
fn numbering_and_markup_go_and_generic_or_short_headings_are_left_out() {
    assert_eq!(clean("2.1 Ideias para o `Cortex`"), "Ideias para o Cortex");
    assert_eq!(
        clean("R9.16 — **Teste** de recuperação"),
        "Teste de recuperação"
    );
    assert_eq!(clean("§4. O ensaio feito"), "O ensaio feito");
    assert_eq!(MIN_WORDS, 3);
    assert!(telling("Como instalar o Cortex"));
    assert!(telling("Introdução ao sistema de pagamentos"));
    for generic in [
        "Introdução",
        "Notas",
        "Notas de rodapé",
        "Resumo final",
        "Introduction",
        "Zusammenfassung",
        "Conclusiones generales",
        "Annexe",
        "مقدمة",
    ] {
        assert!(!telling(generic), "{generic}");
    }
}

#[test]
fn a_pair_never_holds_its_heading_and_points_at_its_section() {
    let long = |w: &str| format!("{w} ").repeat(60);
    let text = format!(
        "# Contratos de arrendamento urbano\n{}\n\n# Notas\n{}\n\n# Pão de fermentação natural\n{}\n\n# Secção curta demais aqui\nPouco.\n",
        long("renda"),
        long("nota"),
        long("massa")
    );
    let mut set = Set::default();
    set.add(&text, 1000);
    let headings: Vec<&str> = set.pairs.iter().map(|p| p.heading.as_str()).collect();
    assert_eq!(
        headings,
        [
            "Contratos de arrendamento urbano",
            "Pão de fermentação natural"
        ],
        "generic and short sections are no questions"
    );
    for p in &set.pairs {
        assert!(set.passages.iter().all(|t| !t.contains(&p.heading)));
        assert!(!p.gold.is_empty());
    }
    let bread = &set.pairs[1];
    assert!(bread
        .gold
        .iter()
        .all(|i| set.passages[*i].contains("massa")));
    // A document without questions adds no passages; a full set takes no more.
    let before = set.passages.len();
    set.add("plain text with no headings at all", 1000);
    set.add(&text, before);
    assert_eq!(set.passages.len(), before);
}

#[test]
fn repeated_headings_are_dropped_and_the_cap_spreads_evenly() {
    let body = "texto ".repeat(80);
    let doc = |h: &str| format!("# {h}\n{body}\n");
    let mut set = Set::default();
    set.add(&doc("Regras da casa nova"), 1000);
    set.add(&doc("Regras da casa nova"), 1000);
    for i in 0..10 {
        set.add(&doc(&format!("Tema número {i} da lista")), 1000);
    }
    set.settle(5);
    assert_eq!(set.pairs.len(), 5);
    assert!(set.pairs.iter().all(|p| p.heading != "Regras da casa nova"));
    assert_ne!(set.pairs[0].heading, set.pairs[1].heading);
}

#[test]
fn the_arithmetic_on_a_tiny_fixture() {
    assert_eq!(first_right(&[4, 2, 9], &[9, 7]), Some(3));
    assert_eq!(
        first_right(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], &[11]),
        None
    );
    // Ranks 1, 2, none, 10: R@1 25, R@10 75, MRR (1 + 0.5 + 0 + 0.1) / 4 = 40.
    let s = scores(&[Some(1), Some(2), None, Some(10)]);
    assert_eq!((s.r1, s.r10, s.mrr), (25.0, 75.0, 40.0));
    assert_eq!(scores(&[]), Scores::default());
    assert_eq!(auc(&[0.9, 0.8], &[0.1, 0.2]), Some(1.0));
    assert_eq!(auc(&[0.5], &[0.5]), Some(0.5));
    assert_eq!(auc(&[0.1], &[0.9]), Some(0.0));
    assert_eq!(auc(&[], &[0.9]), None);
    assert_eq!(top_third(&[0.3, 0.1, 0.2]), 0.3);
    let q = eight_bit(&[vec![0.5, -1.0, 0.004]], &[vec![2.0]]);
    assert_eq!(q, [vec![32.0, -64.0, 0.0]]);
}

/// A library of three passages the fake model reads, in a set of hand-made questions.
fn fake_set() -> Set {
    Set {
        passages: vec![
            "Qualquer das partes pode denunciar o acordo.".into(),
            "Pão de fermentação natural ao sábado.".into(),
            "Horário da loja e contactos.".into(),
        ],
        pairs: vec![
            super::pairs::Pair {
                heading: "Como cancelar o contrato".into(),
                gold: vec![0],
            },
            super::pairs::Pair {
                heading: "pão fresco ao sábado".into(),
                gold: vec![1],
            },
        ],
    }
}

#[tokio::test]
async fn models_elsewhere_are_never_called() {
    let dir = tempfile::tempdir().unwrap();
    // Semantic search on, with a server and a reranker on another computer (TEST-NET-1, never
    // routed): the test asks words only, at once, and calls neither.
    let settings = EmbeddingSettings {
        enabled: true,
        base_url: "http://192.0.2.1/v1".into(),
        model: "remote-model".into(),
        rerank_url: "http://192.0.2.1/v1".into(),
        rerank_model: "remote-reranker".into(),
        ..EmbeddingSettings::default()
    };
    embeddings::save(dir.path(), &settings).unwrap();
    let fake = Fake::start(true).await;
    let started = Instant::now();
    let result = measure(&fake, &settings, &fake_set()).await.unwrap();
    assert!(started.elapsed().as_secs() < 5);
    assert_eq!(
        (result.model, result.meaning, result.reranked),
        (None, None, false)
    );
    assert_eq!(result.search, result.keyword);
    assert!(fake.inputs.lock().unwrap().is_empty());
    assert!(fake.reranks.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_built_in_models_are_measured_on_this_computer() {
    let fake = Fake::start(true).await;
    *fake.prefer.lock().unwrap() = "denunciar".into();
    let dir = tempfile::tempdir().unwrap();
    harrier(dir.path(), embeddings::BUILTIN);
    // Every first result of the fake is sure: with the skip on there would be nothing to rerank.
    let settings = EmbeddingSettings {
        skip_sure_rerank: false,
        ..embeddings::load(dir.path())
    };
    let result = measure(&fake, &settings, &fake_set()).await.unwrap();
    assert_eq!(
        result.model.as_deref(),
        Some(crate::chat::local_models::HARRIER)
    );
    assert!(result.reranked);
    let meaning = result.meaning.unwrap();
    assert_eq!(meaning.r1, 100.0, "the fake reads both questions right");
    let c = result.confidence.unwrap();
    assert!(c.r10_skipping.is_some() && c.rerank_ms.is_some());
    assert_eq!(
        fake.reranks.lock().unwrap().len(),
        2,
        "one rerank per question"
    );
    let inputs = fake.inputs.lock().unwrap().clone();
    assert!(inputs
        .iter()
        .any(|t| t.ends_with("Query: Como cancelar o contrato")));
}

#[tokio::test]
async fn a_sure_first_result_skips_the_reranker_only_when_the_setting_says_so() {
    assert!(embeddings::sure(crate::chat::local_models::HARRIER, 0.02));
    assert!(!embeddings::sure(crate::chat::local_models::HARRIER, 0.01));
    assert!(
        !embeddings::sure("nomic-embed-text", 0.5),
        "other models' scales are unknown"
    );
    for skip in [true, false] {
        let fake = Fake::start(true).await;
        *fake.prefer.lock().unwrap() = "denunciar".into();
        let dir = tempfile::tempdir().unwrap();
        harrier(dir.path(), embeddings::BUILTIN);
        let settings = EmbeddingSettings {
            skip_sure_rerank: skip,
            ..embeddings::load(dir.path())
        };
        embeddings::save(dir.path(), &settings).unwrap();
        let lib = libraries::create(dir.path(), "Contratos", "").unwrap();
        for (name, text) in [
            (
                "contrato.txt",
                "Qualquer das partes pode denunciar o acordo.",
            ),
            ("padaria.txt", "Pão de fermentação natural ao sábado."),
        ] {
            libraries::add_text(dir.path(), &lib.id, name, text).unwrap();
        }
        // The fake model puts the contract far ahead of the bakery: a sure first result.
        let (found, note) = embeddings::retrieval_tests::search_via(
            &fake,
            dir.path(),
            &[],
            "Como cancelo isto?",
            2,
        )
        .await;
        assert_eq!((found[0].document.as_str(), note), ("contrato.txt", None));
        let reranked = fake.reranks.lock().unwrap().len();
        assert_eq!(reranked, usize::from(!skip), "skip {skip}");
        // The self-test follows the same rule.
        let result = measure(&fake, &settings, &fake_set()).await.unwrap();
        assert_eq!(
            fake.reranks.lock().unwrap().len() - reranked,
            if skip { 0 } else { 2 }
        );
        assert!(result.reranked);
    }
}

#[test]
fn a_library_keeps_only_numbers_and_says_when_it_has_too_few_headings() {
    let dir = tempfile::tempdir().unwrap();
    let lib = libraries::create(dir.path(), "Notas", "").unwrap();
    let section = |i: usize| format!("# Tema número {i} da lista\n{}\n\n", words(60));
    libraries::add_text(
        dir.path(),
        &lib.id,
        "a.md",
        &(0..5).map(section).collect::<String>(),
    )
    .unwrap();
    let status = status(dir.path(), &lib.id).unwrap();
    assert_eq!(
        (status.headings, status.minimum, status.last),
        (5, MIN_HEADINGS, None)
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let err = runtime.block_on(run(dir.path(), &lib.id)).unwrap_err();
    assert!(err.to_string().contains("needs 20"), "{err}");
    // A result on disk holds numbers and the model's name, never a heading or a passage.
    let result = SelfTest {
        headings: 25,
        passages: 40,
        model: None,
        keyword: Scores {
            r1: 10.0,
            r10: 30.0,
            mrr: 15.0,
        },
        meaning: None,
        search: Scores {
            r1: 10.0,
            r10: 30.0,
            mrr: 15.0,
        },
        reranked: false,
        confidence: None,
        ran_at: Utc::now(),
    };
    write_json(&result_path(dir.path(), &lib.id).unwrap(), &result).unwrap();
    assert_eq!(
        super::status(dir.path(), &lib.id).unwrap().last,
        Some(result)
    );
}

/// The project's own reports (public text): the fixture a change of model is checked against.
fn reports() -> Set {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/reports");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .collect();
    files.sort();
    let mut set = Set::default();
    for f in files {
        set.add(&std::fs::read_to_string(f).unwrap(), 5_000);
    }
    set.settle(usize::MAX);
    set
}

#[tokio::test]
async fn the_reports_fixture_runs_on_words_alone() {
    let set = reports();
    assert!(set.pairs.len() >= 100, "{} headings", set.pairs.len());
    let result = measure_with(&set, None, None, None, false).await.unwrap();
    eprintln!("reports, words alone: {result:?}");
    // Words alone find some sections but far from all: room for a model to show what it adds.
    assert!(
        (10.0..90.0).contains(&result.keyword.r10),
        "{:?}",
        result.keyword
    );
    assert_eq!(result.search, result.keyword);
}

/// Model servers already running, by model name (`CORTEX_TEST_SERVERS`:
/// `harrier-oss-v1-0.6b=http://127.0.0.1:8081/v1;qwen3-reranker-0.6b=http://127.0.0.1:8082/v1`),
/// for a measurement on a graphics card or with more threads than the app's own servers use.
struct Fixed(Vec<(String, String)>);

impl local::LocalServer for Fixed {
    fn endpoint<'a>(
        &'a self,
        model: &'a str,
    ) -> futures::future::BoxFuture<'a, Result<Option<local::Served>, ChatError>> {
        Box::pin(async move {
            Ok(self
                .0
                .iter()
                .find(|(m, _)| m == model)
                .map(|(_, url)| local::Served {
                    base_url: url.clone(),
                    key: String::new(),
                }))
        })
    }
}

/// The full self-test on the reports with the real harrier and Qwen3 reranker. Run it with
/// `scripts/retrieval-self-test.sh` (the app's own servers: models under
/// `CORTEX_TEST_MODELS/models`, `llama-server` at `CORTEX_LLAMA_SERVER`; or servers already
/// running, `CORTEX_TEST_SERVERS`). `CORTEX_TEST_RERANKED` asks the reranker only that many
/// questions, evenly spread, when the processor is slow. It prints the numbers
/// `docs/modelos-locais-medicoes.md` keeps.
#[tokio::test]
#[ignore]
async fn the_reports_with_the_real_models() {
    let local: Box<dyn local::LocalServer> = match std::env::var("CORTEX_TEST_SERVERS") {
        Ok(list) => Box::new(Fixed(
            list.split(';')
                .filter_map(|pair| pair.split_once('='))
                .map(|(m, u)| (m.trim().to_string(), u.trim().to_string()))
                .collect(),
        )),
        Err(_) => {
            let Ok(models) = std::env::var("CORTEX_TEST_MODELS") else {
                return;
            };
            crate::chat::local_models::init(Path::new(&models));
            Box::new(local::Sidecars)
        }
    };
    let dir = tempfile::tempdir().unwrap();
    harrier(dir.path(), embeddings::BUILTIN);
    let settings = embeddings::load(dir.path());
    let set = reports();
    let started = Instant::now();
    let vectors = vectors(local.as_ref(), &settings, &set)
        .await
        .unwrap()
        .unwrap();
    println!(
        "EMBEDDED {} passages and {} headings in {:.0} s",
        set.passages.len(),
        set.pairs.len(),
        started.elapsed().as_secs_f64()
    );
    let model = Some(settings.model.clone());
    let unreranked = measure_with(&set, model.clone(), Some(&vectors), None, false)
        .await
        .unwrap();
    println!(
        "NO_RERANKER {}",
        serde_json::to_string(&unreranked).unwrap()
    );
    // 8-bit vectors, on the scale of the passages: meaning alone, as stored at a quarter the size.
    let small = Vectors {
        questions: eight_bit(&vectors.questions, &vectors.passages),
        passages: eight_bit(&vectors.passages, &vectors.passages),
    };
    let eight = measure_with(&set, model.clone(), Some(&small), None, false)
        .await
        .unwrap();
    let json_bytes = serde_json::to_string(&vectors.passages).unwrap().len();
    let width = vectors.passages[0].len();
    println!(
        "EIGHT_BIT {} width {width}, per passage: f32 {} B, i8 {} B, today's JSON {} B",
        serde_json::to_string(&eight.meaning).unwrap(),
        width * 4,
        width,
        json_bytes / vectors.passages.len()
    );
    let reranker = embeddings::resolve_reranker(local.as_ref(), &settings)
        .await
        .unwrap();
    let asked: usize = std::env::var("CORTEX_TEST_RERANKED")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(usize::MAX);
    let mut some = set.clone();
    some.settle(asked);
    let keep: Vec<usize> = some
        .pairs
        .iter()
        .map(|p| set.pairs.iter().position(|q| q == p).unwrap())
        .collect();
    let some_vectors = Vectors {
        questions: keep.iter().map(|i| vectors.questions[*i].clone()).collect(),
        passages: vectors.passages.clone(),
    };
    let full = measure_with(&some, model, Some(&some_vectors), reranker.as_ref(), false)
        .await
        .unwrap();
    println!("FULL {}", serde_json::to_string(&full).unwrap());
}
