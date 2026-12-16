//! The card's update from new messages only, the extract without a model, and the budget of
//! the siblings' section.

use std::sync::{Arc, Mutex};

use super::*;

/// A chat whose messages alternate question and answer, starting with a question.
fn chat(said: &[&str]) -> Conversation {
    let mut c = Conversation::new("a".into(), Some("p".into()), None);
    c.title = "Viagem a Lisboa".into();
    for (k, text) in said.iter().enumerate() {
        c.messages.push(if k % 2 == 0 {
            Message::user(*text)
        } else {
            Message::assistant(*text)
        });
    }
    c
}

/// The prompts a fake summariser got.
type Prompts = Arc<Mutex<Vec<String>>>;

/// A fake summariser: keeps every prompt it gets and answers `reply`.
fn fake(
    reply: &str,
) -> (
    Prompts,
    impl FnOnce(String) -> std::future::Ready<Option<String>>,
) {
    let prompts = Arc::new(Mutex::new(Vec::new()));
    let kept = prompts.clone();
    let reply = reply.to_string();
    (prompts, move |prompt: String| {
        kept.lock().unwrap().push(prompt);
        std::future::ready(Some(reply))
    })
}

#[tokio::test]
async fn the_card_is_updated_from_the_new_messages_only() {
    let mut c = chat(&[
        "Where should we stay, Baixa or Alfama?",
        "Both work; Alfama is quieter.",
        "Then we stay in Alfama.",
        "Noted: you stay in Alfama.",
    ]);
    let (prompts, ask) = fake(
        r#"Sure: {"topic": "Lisbon trip", "found": [{"text": "We stay in Alfama.", "messages": [2, 3]}], "open": []}"#,
    );
    let first = update(&c, Some(ask)).await.expect("a card").card;
    assert_eq!(first.topic, "Lisbon trip");
    assert_eq!(first.found[0].messages, vec![2, 3]);
    assert_eq!((first.covers_upto, first.by), (4, CardSource::Model));
    assert!(prompts.lock().unwrap()[0].contains("[0] User: Where should we stay"));

    c.card = Some(first);
    c.messages.push(Message::user("Which day do we fly?"));
    c.messages.push(Message::assistant("You fly on 12 March."));
    let (prompts, ask) = fake(
        r#"{"topic": "Lisbon trip", "found": [{"text": "We stay in Alfama.", "messages": [2, 3]}, {"text": "We fly on 12 March.", "messages": [5]}]}"#,
    );
    let second = update(&c, Some(ask)).await.expect("a card").card;
    let prompt = prompts.lock().unwrap()[0].clone();
    // The earlier messages are not sent again: the previous card stands for them.
    assert!(prompt.contains("[4] User: Which day do we fly?"));
    assert!(prompt.contains("[5] Assistant: You fly on 12 March."));
    assert!(!prompt.contains("Baixa or Alfama") && !prompt.contains("[0]"));
    assert!(prompt.contains("We stay in Alfama."), "the previous card");
    assert_eq!(second.covers_upto, 6);
    assert_eq!(second.found.len(), 2);
}

#[tokio::test]
async fn nothing_new_asks_nothing() {
    let mut c = chat(&["Hi", "Hello"]);
    c.card = Some(ChatCard {
        covers_upto: 2,
        ..ChatCard::default()
    });
    let (prompts, ask) = fake("{}");
    assert!(update(&c, Some(ask)).await.is_none());
    assert!(prompts.lock().unwrap().is_empty());
}

#[test]
fn citations_outside_the_chat_are_dropped() {
    let card = parse(
        r#"{"topic": "T", "found": [{"text": "Decided.", "messages": [4, 9, -1, 4]}]}"#,
        6,
    )
    .unwrap();
    assert_eq!(card.found[0].messages, vec![4]);
}

#[tokio::test]
async fn removed_messages_restart_the_card() {
    let mut c = chat(&["Plan the trip", "Sure."]);
    c.card = Some(ChatCard {
        topic: "Old".into(),
        covers_upto: 10,
        ..ChatCard::default()
    });
    let (prompts, ask) = fake(r#"{"topic": "Trip"}"#);
    let card = update(&c, Some(ask)).await.unwrap().card;
    let prompt = prompts.lock().unwrap()[0].clone();
    assert!(prompt.contains("[0] User: Plan the trip") && prompt.contains("(none yet)"));
    assert_eq!((card.topic.as_str(), card.covers_upto), ("Trip", 2));
}

#[tokio::test]
async fn without_a_model_the_extract_writes_the_card() {
    let c = chat(&[
        "Decidimos: ficamos em Alfama. Reserva feita?",
        "Ótimo, ficam em Alfama. Querem que procure restaurantes perto? Posso ajudar.",
    ]);
    let card = update(&c, None::<fn(String) -> std::future::Ready<Option<String>>>)
        .await
        .unwrap()
        .card;
    assert_eq!(card.by, CardSource::Extract);
    assert_eq!(card.topic, "Viagem a Lisboa");
    assert_eq!(card.found.len(), 1);
    assert!(card.found[0].text.contains("ficamos em Alfama"));
    assert!(card.found[0].text.contains("Ótimo, ficam em Alfama."));
    assert_eq!(card.found[0].messages, vec![0, 1]);
    assert_eq!(card.open[0].text, "Querem que procure restaurantes perto?");
    assert_eq!(card.covers_upto, 2);
}

#[tokio::test]
async fn an_unusable_answer_falls_back_to_the_extract() {
    let mut c = chat(&["Ficamos em Alfama.", "Combinado."]);
    c.card = Some(ChatCard {
        topic: "Lisboa".into(),
        found: vec![CardItem {
            text: "Voo a 12 de março.".into(),
            messages: vec![0],
            from: Vec::new(),
        }],
        covers_upto: 0,
        ..ChatCard::default()
    });
    let (prompts, ask) = fake("I cannot help with that.");
    let card = update(&c, Some(ask)).await.unwrap().card;
    assert_eq!(prompts.lock().unwrap().len(), 1);
    assert_eq!(card.by, CardSource::Extract);
    // The extract builds on the previous card.
    assert_eq!(card.topic, "Lisboa");
    assert_eq!(card.found.len(), 2);
    assert!(card.found[1].text.starts_with("Ficamos em Alfama."));
}

#[test]
fn the_extract_keeps_the_latest_lines() {
    let said: Vec<String> = (0..20).map(|k| format!("Point {k}.")).collect();
    let refs: Vec<&str> = said.iter().map(String::as_str).collect();
    let card = extract(&chat(&refs)).unwrap();
    assert_eq!(card.found.len(), MAX_FOUND);
    assert_eq!(card.found.last().unwrap().messages, vec![18, 19]);
}

fn row(k: usize, found: usize) -> (ConversationSummary, ChatCard) {
    let mut c = Conversation::new(format!("chat-{k}"), Some("p".into()), None);
    c.title = format!("Chat {k}");
    let summary = cortex_store::index::summarize(&c);
    let card = ChatCard {
        topic: format!("Topic {k}"),
        found: (0..found)
            .map(|i| CardItem {
                text: format!(
                    "Chat {k} decided thing number {i}, {}",
                    "with detail ".repeat(15)
                ),
                messages: vec![i],
                from: Vec::new(),
            })
            .collect(),
        ..ChatCard::default()
    };
    (summary, card)
}

#[test]
fn the_section_names_each_chat_and_cites_messages() {
    let mut alfama = row(1, 0);
    alfama.1.found.push(CardItem {
        text: "We stay in Alfama.".into(),
        messages: vec![2, 3],
        from: Vec::new(),
    });
    let text = prompt_section(&[alfama], CARDS_BUDGET).unwrap();
    assert!(text.contains("- Chat \"Chat 1\""));
    // Each message as the tag `search_project` gives, so the answer cites it the same way.
    assert!(text.contains("Decided or found: We stay in Alfama. [chat:chat-1#2] [chat:chat-1#3]"));
    assert!(text.contains("cite its tag"));
    assert!(text.contains("say which chat it came from"));
    assert!(prompt_section(&[], CARDS_BUDGET).is_none());
}

#[test]
fn the_section_keeps_to_its_budget() {
    let rows: Vec<_> = (0..12).map(|k| row(k, 6)).collect();
    let text = prompt_section(&rows, CARDS_BUDGET).unwrap();
    let measured = tokens(&text);
    assert!(measured <= CARDS_BUDGET, "{measured} tokens");
    assert!(
        measured > CARDS_BUDGET / 2,
        "the budget is used: {measured}"
    );
    // The most recent come first, and the rest are counted.
    assert!(text.contains("\"Chat 0\"") && !text.contains("\"Chat 11\""));
    let shown = text.matches("\n- Chat \"").count();
    assert!(text.ends_with(&format!(
        "({} more chats of the project are not shown.)",
        12 - shown
    )));
    // A small card after one that does not fit still gets in.
    let rows = vec![row(0, 6), row(1, 6), row(2, 6), row(3, 0)];
    let text = prompt_section(&rows, 700).unwrap();
    assert!(tokens(&text) <= 700);
    assert!(text.contains("\"Chat 3\""));
}

#[tokio::test]
async fn the_update_proposes_decisions_and_traces_what_lines_cite() {
    let mut c = chat(&[
        "Where do we stay?",
        "From the chat \"Viagem\": Alfama [chat:1a2b3c4d#2], as decided [decision: d1234567].",
        "Ok, Alfama it is.",
        "Booked.",
    ]);
    c.id = "9f9f9f9f-0000".into();
    let (_, ask) = fake(
        r#"{"topic": "Stay", "found": [{"text": "We stay in Alfama.", "messages": [1, 2]}, {"text": "Booked.", "messages": [3]}],
            "decisions": [{"text": "We stay in Alfama.", "messages": [2]}, {"text": " ", "messages": []}]}"#,
    );
    let updated = update(&c, Some(ask)).await.unwrap();
    assert_eq!(updated.decisions.len(), 1);
    assert_eq!(updated.decisions[0].messages, vec![2]);
    // The line citing message 1 came from another chat and a decision; the other from neither.
    assert_eq!(
        updated.card.found[0].from,
        vec!["chat:1a2b3c4d".to_string(), "decision:d1234567".to_string()]
    );
    assert!(updated.card.found[1].from.is_empty());
    // The extract traces too, and proposes nothing; a tag of the chat itself is not a source.
    c.messages[1] = Message::assistant("See [chat:9f9f9f9f#0] and [chat:1a2b3c4d#2].");
    let none = update(&c, None::<fn(String) -> std::future::Ready<Option<String>>>)
        .await
        .unwrap();
    assert!(none.decisions.is_empty());
    assert_eq!(none.card.found[0].from, vec!["chat:1a2b3c4d".to_string()]);
}
