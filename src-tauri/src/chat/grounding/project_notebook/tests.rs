//! The notebook's rules without the store: sections, whose each section is, the merge where the
//! person's word wins, consolidation with a fake model and the extract, and the prompt budget
//! shared with the sibling cards.

use chrono::{Duration, TimeZone};

use super::*;
use crate::chat::kept_here::Chats;
use crate::chat::store::{CardItem, CardSource, Conversation};

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 16, 12, 0, 0).unwrap()
}

fn proposal(heading: &str, body: &str) -> Proposal {
    Proposal {
        heading: heading.into(),
        body: body.into(),
        ..Proposal::default()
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
                from: Vec::new(),
            })
            .collect(),
        open: vec![CardItem {
            text: "Which day do we fly?".into(),
            messages: vec![3],
            from: Vec::new(),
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
        repo_ids: vec![],
        agent_ids: vec![],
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
        &[],
        Some(|prompt: String| {
            *asked.lock().unwrap() = prompt;
            async { Some(r###"Sure: {"sections": [{"heading": "## Stay", "body": "# Big\nAlfama, two rooms."}]}"###.to_string()) }
        }),
    )
    .await
    .unwrap();
    assert_eq!(by, WrittenBy::Model);
    let got: Vec<(&str, &str)> = sections
        .iter()
        .map(|s| (s.heading.as_str(), s.body.as_str()))
        .collect();
    assert_eq!(got, [("Stay", "### Big\nAlfama, two rooms.")]);
    // It named no chat: it was built from every chat folded in.
    assert_eq!(sections[0].sources, ["a"]);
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
    let (sections, by) = consolidate("Lisbon", "", &Record::default(), &cards, &[], none)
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
        &[],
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
        record: Record::default(),
        markdown: long_notebook(30),
        updated_at: now(),
    };
    let full = project_context(
        &project("Rules.", ShareMode::Cards),
        None,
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
    let alone = project_context(&project("", ShareMode::Cards), None, None, &many, false);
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
        record: Record::default(),
        markdown: "## Stay\n\nAlfama.\n".into(),
        updated_at: now(),
    };
    let ctx = project_context(
        &project("Two adults.", ShareMode::Cards),
        None,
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
    let off = project_context(
        &project("", ShareMode::Off),
        None,
        Some(&notebook),
        &rows,
        false,
    );
    assert!(off.cards.is_none() && off.used.chats.is_empty() && off.used.notebook.is_some());
    assert!(!off.used.instructions);
    // A built-in local model gets its brief: only the instructions.
    let local = project_context(
        &project("Two adults.", ShareMode::Cards),
        None,
        Some(&notebook),
        &rows,
        true,
    );
    assert!(local.notebook.is_none() && local.cards.is_none());
    assert!(
        local.used.instructions && local.used.notebook.is_none() && local.used.chats.is_empty()
    );
}

fn from_chats(heading: &str, body: &str, chats: &[&str]) -> Proposal {
    Proposal {
        sources: chats.iter().map(|c| c.to_string()).collect(),
        ..proposal(heading, body)
    }
}

#[test]
fn merge_remembers_the_chats_each_section_came_from() {
    let (md, record) = written(&[from_chats("Stay", "Alfama.", &["a"])]);
    assert_eq!(record.cortex[0].sources, ["a"]);
    // A rewrite adds the new chats; an untouched section keeps its own.
    let (md, record) = merge(
        &md,
        &record,
        &[
            from_chats("Stay", "Alfama, two rooms.", &["b"]),
            from_chats("Flights", "12 March.", &["c"]),
        ],
        now(),
    )
    .unwrap();
    assert_eq!(record.cortex[0].sources, ["a", "b"]);
    assert_eq!(record.cortex[1].sources, ["c"]);
    let (_, record) = merge(
        &md,
        &record,
        &[from_chats("Flights", "13 March.", &["c"])],
        now(),
    )
    .unwrap();
    assert_eq!(record.cortex[0].sources, ["a", "b"]);
}

#[test]
fn retract_drops_only_cortex_sections_built_only_from_retracted_chats() {
    let (md, record) = written(&[
        from_chats("Stay", "Alfama.", &["a"]),
        from_chats("Budget", "2000 €.", &["a", "b"]),
        from_chats("Flights", "12 March.", &["b"]),
        proposal("Old", "Written before sources were kept."),
    ]);
    // The person also wrote a section about what chat A said.
    let md = format!("{md}\n## Our notes\n\nAlfama is near the river.\n");
    let (left, next) = retract(&md, &record, &["a".to_string()], &[]).expect("a change");
    assert!(!left.contains("## Stay"), "{left}");
    for kept in ["## Budget", "## Flights", "## Old", "## Our notes"] {
        assert!(left.contains(kept), "{kept} in {left}");
    }
    assert!(next.cortex.iter().all(|w| w.heading != "Stay"));
    // Not dismissed: if the chat shares again, the section may come back.
    assert!(next.dismissed.is_empty());
    assert!(retract(&left, &next, &["a".to_string()], &[]).is_none());
    assert!(retract(&md, &record, &[], &[]).is_none());
    // A chat whose card lost lines taints every section it helped build, to be written again.
    let (left, _) = retract(&md, &record, &[], &["b".to_string()]).expect("a change");
    assert!(!left.contains("## Budget") && !left.contains("## Flights"));
    assert!(left.contains("## Stay") && left.contains("## Old"));
    // A Cortex section the person edited is theirs, and stays.
    let edited = md.replace("Alfama.", "Alfama, we love it.");
    assert!(retract(&edited, &record, &["a".to_string()], &[]).is_none());
}

#[tokio::test]
async fn the_model_names_the_chats_and_hears_of_withdrawn_decisions() {
    let cards = vec![
        row("a", "Viagem", &["Ficamos em Alfama."], now()),
        row("b", "Voos", &["Voo a 12."], now()),
    ];
    let asked = std::sync::Mutex::new(String::new());
    let (sections, _) = consolidate(
        "Lisbon",
        "",
        &Record::default(),
        &cards,
        &["Jantar no Ramiro".to_string()],
        Some(|prompt: String| {
            *asked.lock().unwrap() = prompt;
            async {
                Some(r#"{"sections": [{"heading": "Flights", "body": "12 March.", "chats": [2, 9]}]}"#.to_string())
            }
        }),
    )
    .await
    .unwrap();
    assert_eq!(sections[0].sources, ["b"]);
    let prompt = asked.lock().unwrap().clone();
    assert!(prompt.contains("1. Chat \"Viagem\"") && prompt.contains("2. Chat \"Voos\""));
    assert!(
        prompt.contains("Decisions the user withdrew") && prompt.contains("- Jantar no Ramiro")
    );
    // The extract's sections come from their one chat.
    let none: Option<Ask> = None;
    let (sections, _) = consolidate("Lisbon", "", &Record::default(), &cards, &[], none)
        .await
        .unwrap();
    assert_eq!(sections[1].sources, ["b"]);
}

#[test]
fn decisions_come_first_in_the_project_budget_and_are_counted() {
    use crate::chat::decision_log::{Log, DECISIONS_BUDGET};
    let mut log = Log::default();
    for i in 0..40 {
        log.add(
            &format!("Decision {i}: {}", "detail ".repeat(20)),
            None,
            now(),
        )
        .unwrap();
    }
    log.propose("Not decided yet", None, None, now());
    let many: Vec<_> = (0..20)
        .map(|i| {
            row(
                &format!("c{i}"),
                "Chat",
                &["Something long enough to count."],
                now(),
            )
        })
        .collect();
    let notebook = NotebookText {
        record: Record::default(),
        markdown: long_notebook(30),
        updated_at: now(),
    };
    let ctx = project_context(
        &project("", ShareMode::Cards),
        Some(&log),
        Some(&notebook),
        &many,
        false,
    );
    let d = ctx.decisions.as_deref().unwrap();
    let n = ctx.notebook.as_deref().unwrap();
    assert!(tokens(d) <= DECISIONS_BUDGET);
    assert!(!d.contains("Not decided yet"));
    assert!(tokens(d) + tokens(n) <= PROJECT_BUDGET);
    assert!(tokens(n) <= PROJECT_BUDGET - tokens(d));
    let all = tokens(d) + tokens(n) + ctx.cards.as_deref().map_or(0, tokens);
    assert!(all <= PROJECT_BUDGET, "{all}");
    assert!(ctx.used.decisions > 0 && ctx.used.decisions < 40);
    assert_eq!(
        d.matches("[decision: ").count(),
        ctx.used.decisions + 1,
        "the header's example and one tag per decision shown"
    );
}

#[test]
fn project_rules_glossary_respects_remaining_budget() {
    let mut context = project_context(&project("", ShareMode::Cards), None, None, &[], false);
    context.add_terms(vec!["term: a".into(); 500]);
    assert!(tokens(context.glossary.as_ref().unwrap()) <= 400);
    context.glossary = None;
    context.decisions = Some("decision ".repeat(3000));
    context.add_terms(vec!["term: a".into()]);
    assert!(context.glossary.is_none());
}

/// A record of Cortex's sections, each from the chats named.
fn record_of(sections: &[(&str, &str, &[&str])]) -> Record {
    let written = sections.iter().map(|(heading, body, from)| Written {
        heading: (*heading).into(),
        fingerprint: fingerprint(body),
        sources: from.iter().map(|c| c.to_string()).collect(),
    });
    Record {
        cortex: written.collect(),
        ..Record::default()
    }
}

/// The chats of each section of `after` once the person made it from `before`.
fn traced(record: &Record, before: &str, after: &str) -> Vec<(String, String)> {
    let mut record = record.clone();
    record.trace(before, after);
    let notebook = Notebook::parse(after);
    let chats = |h: &str| record.chats(h).into_iter().collect::<Vec<_>>().join(" ");
    let all = notebook.parts().filter(|(_, text)| !text.is_empty());
    all.map(|(h, _)| (h.to_string(), chats(h))).collect()
}

const PAY: &str = "- The salary of Rui goes up in March\n- Nothing yet";
const SOWN: &str = "- Tomatoes were sown by the south wall\n- Nothing yet";

#[test]
fn a_section_keeps_its_chats_whatever_the_person_does_to_it() {
    let record = record_of(&[("Pay", PAY, &["secret"]), ("Garden", SOWN, &["open"])]);
    let before = format!("## Pay\n\n{PAY}\n\n## Garden\n\n{SOWN}\n");
    let of = |after: &str| {
        let all = traced(&record, &before, after);
        let all = all.iter().map(|(h, c)| format!("{h}: {c}"));
        all.collect::<Vec<_>>().join("; ")
    };
    let whole = "Pay: secret; Garden: open";
    assert_eq!(of(&before), whole);
    assert_eq!(of(&before.replace("March", "April")), whole, "a word");
    assert_eq!(
        of(&before.replace("## Pay", "## Wages")),
        "Wages: secret; Garden: open"
    );
    let all_new = format!("## Wages\n\nIn other words altogether\n\n## Garden\n\n{SOWN}\n");
    assert_eq!(
        of(&all_new),
        "Wages: secret; Garden: open",
        "renamed and rewritten"
    );
    let split = before.replace(
        "- Nothing yet\n\n## Garden",
        "\n## Later\n\n- Nothing yet\n\n## Garden",
    );
    assert!(of(&split).starts_with("Pay: secret; "), "{}", of(&split));
    let split = before.replace("## Pay\n\n", "## Pay\n\nSee below\n\n## Rises\n\n");
    assert_eq!(of(&split), "Pay: secret; Rises: secret; Garden: open");
    let line = "- The salary of Rui goes up in March";
    let moved = before.replace(&format!("{line}\n"), "") + line + "\n";
    assert_eq!(of(&moved), "Pay: secret; Garden: open secret");
    let on_top = format!("The *salary* of Rui goes up in [[March]]\n\n{before}");
    assert_eq!(
        of(&on_top),
        format!(": secret; {whole}"),
        "to the top, with marks"
    );
}

/// What two sections said already, and a few words as any notebook has, spread nothing.
#[test]
fn a_common_line_does_not_spread_a_chat() {
    let ordinary = "We will look at this again next week";
    let (pay, garden) = (
        format!("{PAY}\n- {ordinary}"),
        format!("{SOWN}\n- {ordinary}"),
    );
    let record = record_of(&[("Pay", &pay, &["secret"]), ("Garden", &garden, &["open"])]);
    let before = format!("## Pay\n\n{pay}\n\n## Garden\n\n{garden}\n\n## Ideas\n\nA pond\n");
    let of = |after: &str, heading: &str| {
        let all = traced(&record, &before, after);
        all.into_iter().find(|(h, _)| h == heading).unwrap().1
    };
    // Both had the sentence: editing something else joins nothing.
    let edited = before.replace("A pond", "A pond and a bench");
    assert_eq!(of(&edited, "Garden"), "open");
    assert_eq!(of(&edited, "Ideas"), "");
    // The short words of both, typed in a third one.
    let typed = before.replace("A pond", "- Nothing yet\n- March\n- Pay");
    assert_eq!(of(&typed, "Ideas"), "");
    // It errs to the closed side for a whole sentence, which may have been copied.
    let typed = before.replace("A pond", ordinary);
    assert_eq!(of(&typed, "Ideas"), "open secret");
    assert_eq!(of(&typed, "Garden"), "open");
}

/// A short text that was all of its section counts when it left it, and not when both have it.
#[test]
fn a_short_text_counts_only_when_it_left_its_section() {
    let record = record_of(&[
        ("PIN", "4711", &["secret"]),
        ("Status", "Nothing yet", &["secret"]),
    ]);
    let before = "## PIN\n\n4711\n\n## Status\n\nNothing yet\n\n## Ideas\n\nA pond\n";
    let ideas = |after: &str| {
        let all = traced(&record, before, after);
        all.into_iter().find(|(h, _)| h == "Ideas").unwrap().1
    };
    let moved = "## PIN\n\nSee below\n\n## Status\n\nNothing yet\n\n## Ideas\n\nA pond\n4711\n";
    assert_eq!(ideas(moved), "secret");
    assert_eq!(ideas(&before.replace("A pond", "Nothing yet")), "");
}

/// Cortex's next update keeps where the person's sections came from, and leaves it out of the sections
/// that a model gets.
#[test]
fn an_update_keeps_the_chats_of_what_the_person_changed() {
    let dir = tempfile::tempdir().unwrap();
    let mut chat = crate::chat::store::Conversation::new("secret".into(), None, None);
    chat.confidential = true;
    crate::chat::store::save_conversation(dir.path(), &chat).unwrap();
    let chats = Chats::now(dir.path());
    let record = record_of(&[("Pay", PAY, &["secret"]), ("Garden", SOWN, &["open"])]);
    let markdown = format!("## Pay\n\n{PAY} at last\n\n## Garden\n\n{SOWN}\n");
    let proposal = |heading: &str| Proposal {
        heading: heading.into(),
        body: "New words".into(),
        sources: vec!["open".into()],
        ..Proposal::default()
    };
    let proposals = record.beside(&markdown, &[proposal("Garden"), proposal("pay")], &chats);
    let (merged, next) = merge(&markdown, &record, &proposals, now()).unwrap();
    assert!(
        merged.contains("at last") && merged.contains("## pay (2)"),
        "{merged}"
    );
    assert!(next.stays("Pay", &chats) && !next.stays("pay (2)", &chats));
    let mut text = NotebookText {
        markdown: merged,
        record: next.clone(),
        updated_at: now(),
    };
    assert_eq!(text.set_apart(&chats), 1);
    assert!(!text.markdown.contains("salary") && text.markdown.contains("Garden"));
    // The person deletes it: its heading is not named to a model either, and comes back closed.
    let markdown = format!("## Garden\n\n{SOWN}\n");
    let (merged, next) = merge(&markdown, &record, &[proposal("Shed")], now()).unwrap();
    assert!(next.dismissed.iter().any(|h| h == "Pay") && next.stays("Pay", &chats));
    let mut text = NotebookText {
        markdown: merged,
        record: next,
        updated_at: now(),
    };
    text.set_apart(&chats);
    assert!(!text.record.dismissed.iter().any(|h| h == "Pay"));
}
