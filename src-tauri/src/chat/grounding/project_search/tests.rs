//! Tests of project search: ranking, scope, citations and the keyword-only path.

use super::*;
use crate::chat::artifact_gate::Reader;
use crate::chat::store::{save_conversation, CardItem, ChatCard, Conversation};
use rig_core::completion::Message;

const A: &str = "aaaaaaaa-1111-4111-8111-111111111111";
const B: &str = "bbbbbbbb-2222-4222-8222-222222222222";
const ME: &str = "cccccccc-3333-4333-8333-333333333333";

#[test]
fn card_excerpt_keeps_a_match_after_a_long_introduction() {
    let text = format!("{}Alfama {}", "船 ".repeat(300), "fim ".repeat(80));
    let passage = excerpt_limit(&text, "alfama", 120);
    assert!(passage.contains("Alfama"));
    assert!(passage.chars().count() <= 130);
}

fn project(id: &str) -> Project {
    Project {
        id: id.into(),
        name: "Lisboa".into(),
        instructions: String::new(),
        tone: String::new(),
        icon: String::new(),
        library_id: None,
        repo_ids: vec![],
        agent_ids: vec![],
        share_mode: ShareMode::Cards,
        sources: Vec::new(),
    }
}

fn chat(id: &str, project: &str, title: &str, said: &[&str]) -> Conversation {
    let mut c = Conversation::new(id.into(), Some(project.into()), None);
    c.title = title.into();
    for (i, text) in said.iter().enumerate() {
        c.messages.push(if i % 2 == 0 {
            Message::user(*text)
        } else {
            Message::assistant(*text)
        });
    }
    c
}

fn card(topic: &str, found: &str, message: usize) -> ChatCard {
    ChatCard {
        topic: topic.into(),
        found: vec![CardItem {
            text: found.into(),
            messages: vec![message],
            from: Vec::new(),
        }],
        ..ChatCard::default()
    }
}

/// A project "p" with two chats that share, and the asking chat.
fn setup(dir: &Path) {
    let mut a = chat(
        A,
        "p",
        "Alojamento",
        &[
            "Where should we stay?",
            "Alfama has the best apartment for us.",
            "Book it.",
            "Booked the Alfama apartment for May.",
        ],
    );
    a.card = Some(card("Where to stay", "Staying in Alfama", 3));
    save_conversation(dir, &a).unwrap();
    save_conversation(
        dir,
        &chat(
            B,
            "p",
            "Orçamento",
            &["The apartment budget?", "Up to 900 euros a month."],
        ),
    )
    .unwrap();
    save_conversation(dir, &chat(ME, "p", "New", &["Alfama apartment again?"])).unwrap();
}

async fn found(dir: &Path, project: &Project, query: &str) -> Vec<Found> {
    let (found, note) = search(dir, project, ME, query, &Gate::new(Reader::Cloud)).await;
    // No embedding model is set up: keyword search answers alone and says nothing about it.
    assert_eq!(note, None);
    found
}

#[tokio::test]
async fn vault_search_uses_live_pages_once_and_excludes_history() {
    let data = tempfile::tempdir().unwrap();
    let dir = data.path();
    let root = dir.join("notes");
    std::fs::create_dir_all(root.join("Caderno")).unwrap();
    std::fs::write(root.join("Caderno/Other.md"), "unrelatedword").unwrap();
    super::super::notes::attach(dir, "p", Some(root.canonicalize().unwrap())).unwrap();
    let p = project("p");
    crate::chat::project_notebook::stored::save_by_person(
        &crate::chat::artifacts::ArtifactStore::local(dir),
        &p,
        "## Stay\n\nobsoleteword",
    )
    .unwrap();
    std::fs::write(root.join("Caderno/Stay.md"), "currentword").unwrap();
    assert!(found(dir, &p, "obsoleteword").await.is_empty());
    let results = found(dir, &p, "currentword").await;
    assert_eq!(results.len(), 1);
    assert!(matches!(results[0].origin, Origin::Notebook { .. }));
    assert_eq!(found(dir, &p, "unrelatedword").await.len(), 1);
}

#[tokio::test]
async fn vault_notes_stay_in_the_attached_subfolder_until_detach() {
    use crate::chat::grounding::notes::attach;
    let data = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("Trip");
    std::fs::create_dir(&folder).unwrap();
    let path = folder.join("Plan.md");
    let text = "# Plan\n\nAlfama ^stay";
    std::fs::write(&path, text).unwrap();
    std::fs::write(root.path().join("Other.md"), text).unwrap();
    attach(data.path(), "p", Some(folder.canonicalize().unwrap())).unwrap();
    let grant = crate::chat::grounding::notes::grant(data.path(), "p").unwrap();
    let session = grant.open(data.path()).unwrap();
    let locations = note_locations(&session, "Alfama");
    assert_eq!(locations.len(), 1);
    assert_eq!(locations[0].0, session.id);
    assert_eq!(locations[0].1, "Plan.md");
    assert_eq!(locations[0].2, 3);
    let hits = found(data.path(), &project("p"), "Alfama").await;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].to_json()["line"], 3);
    assert_eq!(hits[0].to_json()["path"], "Plan.md");
    assert!(hits[0].cite().starts_with("[note:"));
    assert!(found(data.path(), &project("q"), "Alfama").await.is_empty());
    attach(data.path(), "p", None).unwrap();
    assert!(found(data.path(), &project("p"), "Alfama").await.is_empty());
    assert_eq!(std::fs::read_to_string(path).unwrap(), text);
}

#[tokio::test]
async fn ranks_the_message_with_every_word_first() {
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let results = found(dir.path(), &project("p"), "Alfama apartment").await;
    let cites: Vec<String> = results.iter().map(Found::cite).collect();
    // The two messages of A with both words come first; B's has only "apartment".
    let mut top: Vec<&str> = cites[..2].iter().map(String::as_str).collect();
    top.sort();
    assert_eq!(
        top,
        vec!["[chat:aaaaaaaa#1]", "[chat:aaaaaaaa#3]"],
        "{cites:?}"
    );
    assert!(cites.iter().any(|c| c.starts_with("[chat:bbbbbbbb")));
    assert!(results
        .iter()
        .any(|f| matches!(f.origin, Origin::Card { .. })));
    // The same search gives the same order.
    let again: Vec<String> = found(dir.path(), &project("p"), "Alfama apartment")
        .await
        .iter()
        .map(Found::cite)
        .collect();
    assert_eq!(again, cites);
}

#[tokio::test]
async fn results_cite_the_chat_and_message() {
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let results = found(dir.path(), &project("p"), "900 euros").await;
    assert_eq!(results.len(), 1);
    let value = results[0].to_json();
    assert_eq!(value["cite"], "[chat:bbbbbbbb#1]");
    assert_eq!(value["chat"], B);
    assert_eq!(value["title"], "Orçamento");
    assert_eq!(value["message"], 1);
    assert_eq!(value["kind"], "message");
    assert!(value["text"].as_str().unwrap().contains("900 euros"));
    // A card item cites the first message it came from.
    let item = found(dir.path(), &project("p"), "staying")
        .await
        .into_iter()
        .find(|f| matches!(f.origin, Origin::Card { .. }))
        .unwrap();
    assert_eq!(item.cite(), "[chat:aaaaaaaa#3]");
}

#[tokio::test]
async fn keeps_to_the_project_and_its_sharing() {
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    // Another project, a chat that does not share, and a temporary chat all mention Alfama.
    save_conversation(
        dir.path(),
        &chat(
            "dddddddd-4444",
            "q",
            "Other trip",
            &["Alfama in another project."],
        ),
    )
    .unwrap();
    let mut private = chat("eeeeeeee-5555", "p", "Private", &["Alfama, privately."]);
    private.share_with_project = false;
    save_conversation(dir.path(), &private).unwrap();
    let mut temporary = chat("ffffffff-6666", "p", "Temp", &["Alfama, for a moment."]);
    temporary.temporary = true;
    save_conversation(dir.path(), &temporary).unwrap();
    let chats: Vec<String> = found(dir.path(), &project("p"), "Alfama")
        .await
        .into_iter()
        .filter_map(|f| match f.origin {
            Origin::Card { chat, .. } | Origin::Message { chat, .. } => Some(chat),
            Origin::Note { .. }
            | Origin::Library { .. }
            | Origin::Notebook { .. }
            | Origin::Decision { .. } => None,
        })
        .collect();
    assert!(!chats.is_empty());
    // Only A: not the asking chat (which says "Alfama" too), nor the others.
    assert!(chats.iter().all(|c| c == A), "{chats:?}");
}

#[tokio::test]
async fn a_project_that_does_not_share_searches_only_its_library() {
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let library = crate::chat::libraries::create(dir.path(), "Lisboa files", "").unwrap();
    crate::chat::libraries::add_text(
        dir.path(),
        &library.id,
        "contrato.md",
        "The Alfama apartment contract: rent is paid on the first day of the month.",
    )
    .unwrap();
    let mut p = project("p");
    p.library_id = Some(library.id.clone());
    let both = found(dir.path(), &p, "Alfama apartment").await;
    assert!(both.iter().any(|f| f.cite() == "[contrato.md]"));
    assert!(both
        .iter()
        .any(|f| matches!(f.origin, Origin::Message { .. })));
    // Chats and library alternate: the library's best passage is among the first two.
    assert!(both[..2].iter().any(|f| f.cite() == "[contrato.md]"));
    p.share_mode = ShareMode::Off;
    let only = found(dir.path(), &p, "Alfama apartment").await;
    assert!(!only.is_empty());
    assert!(only
        .iter()
        .all(|f| matches!(f.origin, Origin::Library { .. })));
    assert_eq!(only[0].to_json()["kind"], "library");
}

#[tokio::test]
async fn the_notebook_is_one_more_source_found_whatever_the_sharing() {
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let mut p = project("p");
    let store = crate::chat::artifacts::ArtifactStore::local(dir.path());
    crate::chat::project_notebook::stored::save_by_person(
        &store,
        &p,
        "## Stay\nThe Alfama apartment, three nights in May.\n\n## Food\nDinner at O Pateo.\n",
    )
    .unwrap();
    let both = found(dir.path(), &p, "Alfama apartment").await;
    // Chats and notebook alternate: the notebook's best section is among the first three.
    let stay = both[..3]
        .iter()
        .find(|f| matches!(&f.origin, Origin::Notebook { section } if section == "Stay"))
        .expect("the notebook's section is found");
    assert_eq!(stay.cite(), "[notebook: Stay]");
    assert_eq!(stay.to_json()["kind"], "notebook");
    assert!(stay.text.contains("three nights"));
    // A section that does not match is not returned.
    assert!(!both
        .iter()
        .any(|f| matches!(&f.origin, Origin::Notebook { section } if section == "Food")));
    // The notebook goes to every chat of the project, so a project that does not share its
    // chats still finds it; the chats are left out.
    p.share_mode = ShareMode::Off;
    let only = found(dir.path(), &p, "Alfama apartment").await;
    assert!(!only.is_empty());
    assert!(only
        .iter()
        .all(|f| matches!(f.origin, Origin::Notebook { .. })));
}

#[test]
fn semantic_ranking_orders_by_closeness_and_skips_what_has_no_vector() {
    let vectors = vec![
        Some(vec![0.0, 1.0]),
        None,
        Some(vec![1.0, 0.1]),
        Some(vec![0.7, 0.7]),
    ];
    assert_eq!(semantic_rank(&[1.0, 0.0], &vectors), vec![2, 3, 0]);
}

#[test]
fn embedding_servers_on_this_computer_count_as_local() {
    let at = |url: &str| EmbeddingSettings {
        base_url: url.into(),
        ..EmbeddingSettings::default()
    };
    assert!(embeds_here(&at(embeddings::BUILTIN)));
    assert!(embeds_here(&at("http://localhost:11434/v1")));
    assert!(embeds_here(&at("http://127.0.0.1:8080/v1")));
    assert!(!embeds_here(&at("https://api.openai.com/v1")));
}

#[test]
fn excerpts_start_near_the_match() {
    let long = format!(
        "{}the Alfama apartment {}",
        "xy ".repeat(200),
        "y ".repeat(300)
    );
    let e = excerpt(&long, "alfama");
    assert!(e.starts_with('…') && e.contains("Alfama apartment"), "{e}");
    assert!(e.chars().count() <= EXCERPT_CHARS + 2);
    // It starts on a whole word.
    let body = e.trim_start_matches('…');
    assert!(body.starts_with("xy ") || body.starts_with("the "), "{e}");
    assert_eq!(excerpt("short text", "missing"), "short text");
    // A match near the start shows the text from its beginning.
    let near = format!(
        "Decidimos ficar num apartamento em Alfama, por noite. {}",
        "z ".repeat(300)
    );
    assert!(excerpt(&near, "noite").starts_with("Decidimos"));
}

fn decide(dir: &Path, change: impl FnOnce(&mut Log)) {
    let store = crate::chat::artifacts::ArtifactStore::local(dir);
    stored::update(
        &store,
        &project("p"),
        stored::Author::Person,
        "Added",
        |log| {
            change(log);
            Ok(())
        },
    )
    .unwrap();
}

#[tokio::test]
async fn active_decisions_are_found_and_cited_and_withdrawn_ones_are_not() {
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let now = chrono::Utc::now();
    let (mut kept, mut gone) = (String::new(), String::new());
    decide(dir.path(), |log| {
        kept = log.add("Rent the Graça flat", None, now).unwrap();
        gone = log.add("Rent the riverside flat", None, now).unwrap();
        log.withdraw(&gone, now).unwrap();
        log.propose("Rent a houseboat flat", None, None, now);
    });
    let results = found(dir.path(), &project("p"), "flat").await;
    let decisions: Vec<&Found> = results
        .iter()
        .filter(|f| matches!(f.origin, Origin::Decision { .. }))
        .collect();
    assert_eq!(decisions.len(), 1, "{results:?}");
    assert_eq!(decisions[0].cite(), format!("[decision: {kept}]"));
    assert_eq!(decisions[0].to_json()["kind"], "decision");
    assert!(!results
        .iter()
        .any(|f| f.text.contains("riverside") || f.text.contains("houseboat")));
    // Decisions go to every chat: a project that does not share still finds them.
    let mut closed = project("p");
    closed.share_mode = ShareMode::Off;
    let results = found(dir.path(), &closed, "Graça").await;
    assert!(results
        .iter()
        .any(|f| matches!(f.origin, Origin::Decision { .. })));
}

#[tokio::test]
async fn sharing_filters_saved_sources_before_consolidation() {
    use crate::chat::project_notebook::{fingerprint, stored as notes, Record, Written};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    setup(path);
    let mut p = project("p");
    decide(path, |log| {
        log.add(
            "Reserve azulejos",
            Some(crate::chat::decision_log::Source {
                chat: A.into(),
                title: "A".into(),
                message: Some(1),
            }),
            chrono::Utc::now(),
        )
        .unwrap();
    });
    let record = Record {
        cortex: vec![
            Written {
                heading: "Plan".into(),
                fingerprint: fingerprint("Buy azulejos"),
                sources: vec![A.into(), B.into()],
            },
            Written {
                heading: "Budget".into(),
                fingerprint: fingerprint("Save for azulejos"),
                sources: vec![B.into()],
            },
        ],
        ..Record::default()
    };
    notes::save(
        &crate::chat::artifacts::ArtifactStore::local(path),
        &p,
        "## Plan\nBuy azulejos\n\n## Budget\nSave for azulejos\n\n## Personal\nMuseum",
        &record,
        notes::Author::Cortex { model: None },
        "Updated",
    )
    .unwrap();
    let hits = found(path, &p, "azulejos").await;
    assert!(hits
        .iter()
        .any(|h| matches!(h.origin, Origin::Decision { .. })));
    assert!(hits.iter().any(|h| h.cite() == "[notebook: Plan]"));
    let mut b = chat(
        B,
        "p",
        "Budget",
        &["Cost?", "Buy azulejos [notebook: Plan]"],
    );
    let mut budget = card("Budget", "Save for azulejos", 1);
    crate::chat::chat_cards::trace(&mut budget, &b);
    b.card = Some(budget);
    save_conversation(path, &b).unwrap();
    assert!(found(path, &p, "azulejos")
        .await
        .iter()
        .any(|h| matches!(h.origin, Origin::Message { .. })));
    p.share_mode = ShareMode::Off;
    assert!(found(path, &p, "azulejos").await.is_empty());
    p.share_mode = ShareMode::Cards;
    let mut a = crate::chat::store::load_conversation(path, A).unwrap();
    a.share_with_project = false;
    save_conversation(path, &a).unwrap();
    assert!(found(path, &p, "azulejos").await.is_empty());
    assert_eq!(
        found(path, &p, "Museum").await[0].cite(),
        "[notebook: Personal]"
    );
    notes::delete(&crate::chat::artifacts::ArtifactStore::local(path), &p.id).unwrap();
    assert!(found(path, &p, "azulejos").await.is_empty());
}

#[tokio::test]
async fn what_a_retracted_chat_or_decision_gave_is_not_searched() {
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    // B repeated A's Alfama apartment, citing it, and its card holds the line.
    let mut b = chat(
        B,
        "p",
        "Orçamento",
        &[
            "Which apartment?",
            "The Alfama apartment [chat:aaaaaaaa#3], 900 euros.",
        ],
    );
    let mut line = card("Budget", "Alfama apartment at 900 euros", 1);
    line.found[0].from = vec!["chat:aaaaaaaa".into()];
    b.card = Some(line);
    save_conversation(dir.path(), &b).unwrap();
    // B's line, and B's message citing A; B's own question stays searchable.
    let from_b = |results: &[Found]| {
        results.iter().any(|f| match &f.origin {
            Origin::Card { chat, .. } => chat == B,
            Origin::Message { chat, message, .. } => chat == B && *message == 1,
            _ => false,
        })
    };
    assert!(from_b(
        &found(dir.path(), &project("p"), "Alfama apartment").await
    ));
    // A stops sharing: neither A nor what B took from it is searched.
    let mut a = crate::chat::store::load_conversation(dir.path(), A).unwrap();
    a.share_with_project = false;
    save_conversation(dir.path(), &a).unwrap();
    let results = found(dir.path(), &project("p"), "Alfama apartment").await;
    assert!(!from_b(&results), "{results:?}");
    assert!(results.iter().all(|f| !matches!(&f.origin, Origin::Card { chat, .. } | Origin::Message { chat, .. } if chat == A)));
}

#[tokio::test]
async fn a_withdrawn_decision_takes_its_message_and_the_lines_citing_it() {
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let now = chrono::Utc::now();
    let mut id = String::new();
    decide(dir.path(), |log| {
        let source = crate::chat::decision_log::Source {
            chat: A.into(),
            title: "Alojamento".into(),
            message: Some(3),
        };
        id = log
            .add("Booked the Alfama apartment", Some(source), now)
            .unwrap();
    });
    let hits = |results: &[Found], index: usize| {
        results.iter().any(|f| match &f.origin {
            Origin::Card { chat, message, .. } => chat == A && *message == Some(index),
            Origin::Message { chat, message, .. } => chat == A && *message == index,
            _ => false,
        })
    };
    assert!(hits(
        &found(dir.path(), &project("p"), "Booked Alfama").await,
        3
    ));
    decide(dir.path(), |log| log.withdraw(&id, now).unwrap());
    let results = found(dir.path(), &project("p"), "Booked Alfama").await;
    assert!(!hits(&results, 3), "{results:?}");
    assert!(!results
        .iter()
        .any(|f| matches!(f.origin, Origin::Decision { .. })));
}

#[tokio::test]
async fn a_reranker_on_this_computer_reorders_the_results() {
    use crate::chat::embeddings::retrieval_tests::{harrier, Fake};
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let fake = Fake::start(true).await;
    // The reranker prefers the message that says when it was booked.
    let plain = found(dir.path(), &project("p"), "apartment").await;
    assert_ne!(plain[0].cite(), "[chat:aaaaaaaa#3]", "{plain:?}");
    *fake.prefer.lock().unwrap() = "Booked".into();
    embeddings::save(
        dir.path(),
        &EmbeddingSettings {
            enabled: false,
            ..EmbeddingSettings::default()
        },
    )
    .unwrap();
    let (results, note) = search_via(
        &fake,
        dir.path(),
        &project("p"),
        ME,
        "apartment",
        &Gate::new(Reader::Cloud),
    )
    .await;
    assert_eq!(note, None);
    assert_eq!(results[0].cite(), "[chat:aaaaaaaa#3]", "{results:?}");
    let bodies = fake.reranks.lock().unwrap().clone();
    assert_eq!(bodies.len(), 1);
    // With harrier on too, chats are ranked by meaning first, then reranked: still A's booking first.
    harrier(dir.path(), embeddings::BUILTIN);
    let (results, note) = search_via(
        &fake,
        dir.path(),
        &project("p"),
        ME,
        "apartment",
        &Gate::new(Reader::Cloud),
    )
    .await;
    assert_eq!(note, None);
    assert_eq!(results[0].cite(), "[chat:aaaaaaaa#3]", "{results:?}");
}

#[tokio::test]
async fn confidential_outputs_keep_project_keywords_without_model_contacts() {
    use crate::chat::embeddings::retrieval_tests::{harrier, Fake};
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let fake = Fake::start(true).await;
    harrier(dir.path(), embeddings::BUILTIN);
    let gate = Gate::new(Reader::Here);
    assert!(gate.chat("local", true));
    let (hits, note) = search_via(
        &fake,
        dir.path(),
        &project("p"),
        ME,
        "apartment synthetic4711",
        &gate,
    )
    .await;
    assert_eq!(note, None);
    assert!(!hits.is_empty());
    assert!(fake.inputs.lock().unwrap().is_empty());
    assert!(fake.reranks.lock().unwrap().is_empty());
}

#[tokio::test]
async fn project_results_never_go_to_a_reranker_elsewhere() {
    use crate::chat::embeddings::retrieval_tests::Fake;
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    let plain: Vec<String> = found(dir.path(), &project("p"), "apartment")
        .await
        .iter()
        .map(Found::cite)
        .collect();
    embeddings::save(
        dir.path(),
        &EmbeddingSettings {
            rerank_url: "https://reranker.invalid/v1".into(),
            rerank_model: "rerank-v3.5".into(),
            ..EmbeddingSettings::default()
        },
    )
    .unwrap();
    let fake = Fake::start(true).await;
    let (results, note) = search_via(
        &fake,
        dir.path(),
        &project("p"),
        ME,
        "apartment",
        &Gate::new(Reader::Cloud),
    )
    .await;
    assert_eq!(note, None, "nothing was tried");
    assert_eq!(results.iter().map(Found::cite).collect::<Vec<_>>(), plain);
    assert!(fake.reranks.lock().unwrap().is_empty());
}

#[test]
fn a_chat_kept_here_is_sent_only_to_an_embedding_model_here() {
    let dir = tempfile::tempdir().unwrap();
    setup(dir.path());
    // B runs on a built-in model: its messages stay on this computer.
    let mut b = chat(
        B,
        "p",
        "Orçamento",
        &["The apartment budget?", "Up to 900 euros a month."],
    );
    b.model = Some("local/qwen2.5-0.5b".into());
    save_conversation(dir.path(), &b).unwrap();
    let p = project("p");
    let docs = chat_docs(
        dir.path(),
        &p,
        ME,
        &Retracted::of(Vec::new(), None),
        &Gate::new(Reader::Cloud),
    );
    let of = |chat_id: &str, allowed: &[bool]| {
        docs.iter()
            .zip(allowed)
            .filter(|(d, _)| matches!(&d.origin, Origin::Message { chat, .. } if chat == chat_id))
            .map(|(_, ok)| *ok)
            .collect::<Vec<_>>()
    };
    let remote = sendable(dir.path(), &p, &docs, false);
    assert!(!of(B, &remote).is_empty() && of(B, &remote).iter().all(|ok| !ok));
    assert!(of(A, &remote).iter().all(|ok| *ok));
    let here = sendable(dir.path(), &p, &docs, true);
    assert!(of(B, &here).iter().all(|ok| *ok));
    // The built-in models count as here.
    assert!(embeds_here(&EmbeddingSettings::default()));
}

/// The text of a note goes to no embedding service elsewhere, confidential or not, by the notes tool and
/// by the project's search; and what a reader may not have is not embedded for it on this computer either.
#[tokio::test]
async fn no_note_is_embedded_elsewhere_nor_for_who_may_not_read_it() {
    use crate::chat::embeddings::retrieval_tests::{harrier, Fake};
    use crate::chat::grounding::notes;
    if !crate::chat::audit::isolated("no_note_is_embedded_elsewhere_nor_for_who_may_not_read_it") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    // The record of what is sent needs it: without it nothing would leave at all.
    crate::chat::at_rest::hold(dir, crate::chat::at_rest::new_key());
    setup(dir);
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("Open.md"), "The QUARTZ pond").unwrap();
    std::fs::write(root.path().join("Kept.md"), "The ZIRCON salary").unwrap();
    let root = root.path().canonicalize().unwrap();
    notes::attach(dir, "p", Some(root)).unwrap();
    let session = notes::grant(dir, "p").unwrap().open(dir).unwrap();
    let fake = Fake::start(true).await;
    let gate = || Gate::new(Reader::Cloud);
    let open = || note_docs(&session, |path, _| path != "Kept.md");
    // An address that counts as another machine.
    let far = EmbeddingSettings {
        enabled: true,
        base_url: fake.url.replace("127.0.0.1", "0.0.0.0"),
        ..EmbeddingSettings::default()
    };
    assert!(!embeds_here(&far));
    embeddings::save(dir, &far).unwrap();
    search_via(&fake, dir, &project("p"), ME, "pond salary", &gate()).await;
    let sent = fake.inputs.lock().unwrap().join(" ");
    assert!(
        sent.contains("900 euros"),
        "the service gets the chats: {sent}"
    );
    assert!(
        !sent.contains("QUARTZ") && !sent.contains("ZIRCON"),
        "{sent}"
    );
    let found = note_hits(&fake, dir, &session, "pond", open(), false).await;
    assert_eq!(found.len(), 1, "by its words");
    let sent = fake.inputs.lock().unwrap().join(" ");
    assert!(
        !sent.contains("QUARTZ") && !sent.contains("ZIRCON"),
        "{sent}"
    );
    // On this computer: the vectors are kept by a hash, with none of the words.
    harrier(dir, "");
    note_hits(&fake, dir, &session, "pond", open(), false).await;
    let sent = fake.inputs.lock().unwrap().join(" ");
    assert!(
        sent.contains("QUARTZ") && !sent.contains("ZIRCON"),
        "{sent}"
    );
    let all = || note_docs(&session, |_, _| true);
    let kept = || {
        let file = cache_path(dir, &format!("notes-{}", session.id));
        crate::chat::at_rest::read_to_string(file).unwrap()
    };
    note_hits(&fake, dir, &session, "pond", all(), false).await;
    let hash = text_hash("The ZIRCON salary");
    assert!(kept().contains(&hash) && !kept().contains("ZIRCON"));
    // The next search for a reader that may not have it drops its vector too.
    note_hits(&fake, dir, &session, "pond", open(), false).await;
    assert!(!kept().contains(&hash));
}
