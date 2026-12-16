//! The notebook's rules without the store: sections, whose each section is, the merge where the
//! person's word wins, consolidation with a fake model and the extract, and the prompt budget
//! shared with the sibling cards.

use chrono::{Duration, TimeZone};

use super::*;
use crate::chat::store::{CardItem, CardSource, Conversation};

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 16, 12, 0, 0).unwrap()
}

fn proposal(heading: &str, body: &str) -> Proposal {
    Proposal {
        heading: heading.into(),
        body: body.into(),
    }
}

fn row(
    id: &str,
    title: &str,
    found: &[&str],
    updated: DateTime<Utc>,
) -> (ConversationSummary, ChatCard) {
    let mut c = Conversation::new(id.into(), Some("trip".into()), None);
    c.title = title.into();
    let summary = cortex_store::index::summarize(&c);
    let card = ChatCard {
        topic: format!("{title} topic"),
        found: found
            .iter()
            .map(|t| CardItem {
                text: (*t).into(),
                messages: vec![1],
            })
            .collect(),
        open: vec![CardItem {
            text: "Which day do we fly?".into(),
            messages: vec![3],
        }],
        covers_upto: 4,
        by: CardSource::Model,
        updated_at: Some(updated),
    };
    (summary, card)
}

fn project(instructions: &str, share_mode: ShareMode) -> Project {
    Project {
        id: "trip".into(),
        name: "Lisbon".into(),
        instructions: instructions.into(),
        tone: String::new(),
        icon: String::new(),
        library_id: None,
        share_mode,
        sources: Vec::new(),
    }
}

/// A first consolidation: the notebook Cortex wrote from `proposals`, and its record.
fn written(proposals: &[Proposal]) -> (String, Record) {
    merge("", &Record::default(), proposals, now()).expect("a first notebook")
}

#[test]
fn sections_are_read_outside_code_fences() {
    let md = "Intro line.\n\n## Goal\n\nA week in May.\n\n```\n## not a heading\n```\n\n## Next steps\n\n- Book the flat\n### Detail\nkept in the body\n";
    let notebook = Notebook::parse(md);
    assert_eq!(notebook.preamble, "Intro line.");
    let headings: Vec<&str> = notebook
        .sections
        .iter()
        .map(|s| s.heading.as_str())
        .collect();
    assert_eq!(headings, ["Goal", "Next steps"]);
    assert!(notebook.sections[0].body.contains("## not a heading"));
    assert!(notebook.sections[1].body.contains("### Detail"));
    // Reading what it renders gives the same notebook.
    assert_eq!(Notebook::parse(&notebook.render()), notebook);
}

#[test]
fn formatting_alone_keeps_a_section_cortex_s() {
    let (md, record) = written(&[proposal("Stay", "* Alfama, near the castle\n* Two rooms")]);
    // What the editor does when it saves: other list marks, escapes, blank lines.
    let edited = md
        .replace("* Alfama", "- Alfama")
        .replace("* Two", "\n- Two");
    assert!(yours(&edited, &record).is_empty());
    // A changed word makes it the person's.
    let changed = md.replace("Two rooms", "Three rooms");
    assert_eq!(yours(&changed, &record), ["Stay"]);
}

#[test]
fn a_person_s_edit_is_kept_and_the_rest_still_updates() {
    let (md, record) = written(&[
        proposal("Stay", "We stay in Alfama."),
        proposal("Next steps", "- Book the flight"),
    ]);
    let edited = md.replace("We stay in Alfama.", "We stay in Graça, not Alfama.");
    let (merged, next) = merge(
        &edited,
        &record,
        &[
            proposal("stay", "We stay in Alfama, two rooms."),
            proposal("Next steps", "- Book the flight\n- Buy museum passes"),
        ],
        now(),
    )
    .expect("a change");
    assert!(merged.contains("We stay in Graça, not Alfama."));
    assert!(!merged.contains("two rooms"));
    assert!(merged.contains("Buy museum passes"));
    // The person's section stays theirs in the next round too.
    assert_eq!(yours(&merged, &next), ["Stay"]);
    let (again, _) = merge(
        &merged,
        &next,
        &[
            proposal("Stay", "Alfama again."),
            proposal("Budget", "900 €"),
        ],
        now(),
    )
    .unwrap();
    assert!(again.contains("We stay in Graça, not Alfama.") && !again.contains("Alfama again."));
    assert!(again.contains("## Budget"));
}

#[test]
fn a_deleted_section_is_not_added_back() {
    let (md, record) = written(&[proposal("Stay", "Alfama."), proposal("Budget", "900 €")]);
    let without_budget = md.replace("## Budget\n\n900 €\n", "");
    let (merged, next) = merge(
        &without_budget,
        &record,
        &[
            proposal("Budget", "1000 €"),
            proposal("Stay", "Alfama, two rooms."),
        ],
        now(),
    )
    .unwrap();
    assert!(!merged.contains("Budget"));
    assert!(merged.contains("two rooms"));
    assert_eq!(next.dismissed, ["Budget"]);
    // Still dismissed later.
    assert!(merge(&merged, &next, &[proposal("budget", "2000 €")], now()).is_none());
}

#[test]
fn new_headings_are_added_at_the_end_and_nothing_is_removed() {
    let md = "My own notes.\n\n## People\n\nAna and Rui.\n";
    let (merged, next) = merge(
        md,
        &Record::default(),
        &[proposal("Goal", "A week in May.")],
        now(),
    )
    .unwrap();
    assert!(merged
        .starts_with("My own notes.\n\n## People\n\nAna and Rui.\n\n## Goal\n\nA week in May."));
    // A proposal for the person's own section is dropped.
    assert!(merge(&merged, &next, &[proposal("People", "Only Ana.")], now()).is_none());
    // A proposal that leaves a section as it is changes nothing.
    assert!(merge(&merged, &next, &[proposal("Goal", "A week in May.")], now()).is_none());
    assert_eq!(next.consolidated_at, Some(now()));
}

#[tokio::test]
async fn consolidation_asks_with_the_cards_and_the_sections_it_may_write() {
    let (md, record) = written(&[proposal("Stay", "Alfama.")]);
    let edited = format!("{md}\n## People\n\nAna and Rui.\n");
    let cards = vec![row("a", "Viagem", &["Ficamos em Alfama."], now())];
    let asked = std::sync::Mutex::new(String::new());
    let (sections, by) = consolidate(
        "Lisbon",
        &edited,
        &record,
        &cards,
        Some(|prompt: String| {
            *asked.lock().unwrap() = prompt;
            async { Some(r###"Sure: {"sections": [{"heading": "## Stay", "body": "# Big\nAlfama, two rooms."}]}"###.to_string()) }
        }),
    )
    .await
    .unwrap();
    assert_eq!(by, WrittenBy::Model);
    assert_eq!(sections, [proposal("Stay", "### Big\nAlfama, two rooms.")]);
    let prompt = asked.lock().unwrap().clone();
    assert!(prompt.contains("Chat \"Viagem\"") && prompt.contains("Ficamos em Alfama."));
    let (yours_part, theirs_part) = prompt
        .split_once("The user's sections, read only:")
        .unwrap();
    assert!(yours_part.contains("## Stay") && theirs_part.contains("## People"));
}

/// A model that is never asked: the type `consolidate` takes when there is no model.
type Ask = fn(String) -> std::future::Ready<Option<String>>;

#[tokio::test]
async fn an_unusable_reply_or_no_model_falls_back_to_the_extract() {
    let cards = vec![
        row("a", "Viagem", &["Ficamos em Alfama."], now()),
        row("b", "Voos", &["Voo a 12 de março."], now()),
    ];
    let none: Option<Ask> = None;
    let (sections, by) = consolidate("Lisbon", "", &Record::default(), &cards, none)
        .await
        .unwrap();
    assert_eq!(by, WrittenBy::Extract);
    assert_eq!(sections.len(), 2);
    assert_eq!(sections[0].heading, "Viagem");
    assert!(sections[0].body.contains("- Ficamos em Alfama."));
    assert!(sections[0].body.contains("- [ ] Which day do we fly?"));
    let (_, by) = consolidate(
        "Lisbon",
        "",
        &Record::default(),
        &cards,
        Some(|_| async { Some("I could not do it.".to_string()) }),
    )
    .await
    .unwrap();
    assert_eq!(by, WrittenBy::Extract);
    // No cards: nothing to do, and the model is not asked.
    let asked = std::sync::atomic::AtomicBool::new(false);
    let nothing = consolidate(
        "Lisbon",
        "",
        &Record::default(),
        &[],
        Some(|_| {
            asked.store(true, std::sync::atomic::Ordering::SeqCst);
            async { None }
        }),
    )
    .await;
    assert!(nothing.is_none() && !asked.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn only_cards_updated_since_the_last_consolidation_are_folded_in() {
    let rows = vec![
        row("a", "Old", &["x"], now() - Duration::hours(2)),
        row("b", "New", &["y"], now()),
    ];
    let since = Some(now() - Duration::hours(1));
    let new: Vec<String> = cards_since(rows.clone(), since)
        .iter()
        .map(|(s, _)| s.id.clone())
        .collect();
    assert_eq!(new, ["b"]);
    assert_eq!(cards_since(rows, None).len(), 2);
}

/// A notebook of `n` sections of about 100 tokens each.
fn long_notebook(n: usize) -> String {
    (0..n)
        .map(|i| format!("## Section {i}\n\n{}\n", "word ".repeat(80)))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_notebook_stays_within_its_budget_in_whole_sections() {
    let md = long_notebook(30);
    let text = notebook_section(&md, NOTEBOOK_BUDGET).unwrap();
    assert!(tokens(&text) <= NOTEBOOK_BUDGET, "{} tokens", tokens(&text));
    assert!(text.contains("## Section 0") && !text.contains("## Section 29"));
    let shown = text.matches("## Section").count();
    assert!(text.contains(&format!(
        "({} more sections of the notebook are not shown.)",
        30 - shown
    )));
    // Every section shown is whole.
    let body = format!("{}word", "word ".repeat(79));
    assert_eq!(text.matches(&body).count(), shown);
    // A short notebook is whole, with no note; an empty one is no section.
    let short = notebook_section("## Stay\n\nAlfama.\n", NOTEBOOK_BUDGET).unwrap();
    assert!(short.contains("## Stay\n\nAlfama.") && !short.contains("not shown"));
    assert!(notebook_section("\n\n", NOTEBOOK_BUDGET).is_none());
}

#[test]
fn notebook_and_cards_share_the_project_budget() {
    let many: Vec<_> = (0..20)
        .map(|k| {
            row(
                &format!("c{k}"),
                &format!("Chat {k}"),
                &[&format!("Decision {k} {}", "with detail ".repeat(20))],
                now(),
            )
        })
        .collect();
    let notebook = NotebookText {
        markdown: long_notebook(30),
        updated_at: now(),
    };
    let full = project_context(
        &project("Rules.", ShareMode::Cards),
        Some(&notebook),
        &many,
        false,
    );
    let (n, c) = (
        full.notebook.as_deref().unwrap(),
        full.cards.as_deref().unwrap(),
    );
    assert!(tokens(n) <= NOTEBOOK_BUDGET);
    assert!(
        tokens(n) + tokens(c) <= PROJECT_BUDGET,
        "{} + {}",
        tokens(n),
        tokens(c)
    );
    // With no notebook the cards get their own budget, as in R4.2.
    let alone = project_context(&project("", ShareMode::Cards), None, &many, false);
    let cards = alone.cards.unwrap();
    assert!(tokens(&cards) <= crate::chat::chat_cards::CARDS_BUDGET);
    assert!(tokens(&cards) > tokens(c));
    assert!(alone.used.chats.len() > full.used.chats.len());
}

#[test]
fn what_a_chat_uses_matches_its_prompt() {
    let rows = vec![
        row("a", "Viagem", &["Ficamos em Alfama."], now()),
        row("b", "Voos", &["Voo a 12."], now()),
    ];
    let notebook = NotebookText {
        markdown: "## Stay\n\nAlfama.\n".into(),
        updated_at: now(),
    };
    let ctx = project_context(
        &project("Two adults.", ShareMode::Cards),
        Some(&notebook),
        &rows,
        false,
    );
    assert!(ctx.used.instructions);
    assert_eq!(ctx.used.notebook, Some(now()));
    let titles: Vec<&str> = ctx.used.chats.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles, ["Viagem", "Voos"]);
    assert_eq!(ctx.used.chats_left_out, 0);
    for title in titles {
        assert!(ctx.cards.as_deref().unwrap().contains(title));
    }
    // Sharing off: no cards and no chats, the notebook still.
    let off = project_context(&project("", ShareMode::Off), Some(&notebook), &rows, false);
    assert!(off.cards.is_none() && off.used.chats.is_empty() && off.used.notebook.is_some());
    assert!(!off.used.instructions);
    // A built-in local model gets its brief: only the instructions.
    let local = project_context(
        &project("Two adults.", ShareMode::Cards),
        Some(&notebook),
        &rows,
        true,
    );
    assert!(local.notebook.is_none() && local.cards.is_none());
    assert!(
        local.used.instructions && local.used.notebook.is_none() && local.used.chats.is_empty()
    );
}
