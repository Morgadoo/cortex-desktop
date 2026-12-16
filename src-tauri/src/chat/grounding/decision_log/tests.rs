//! The log's states: adding, proposing (and not proposing twice), accepting, declining,
//! replacing, withdrawing, refused transitions, and the prompt section with active decisions only.

use super::*;

fn at(day: u32) -> DateTime<Utc> {
    chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 12, day, 10, 0, 0).unwrap()
}

fn from_chat(chat: &str, message: usize) -> Option<Source> {
    Some(Source {
        chat: chat.into(),
        title: "Viagem".into(),
        message: Some(message),
    })
}

#[test]
fn the_person_adds_an_active_decision() {
    let mut log = Log::default();
    let id = log
        .add("  Ficamos   em Alfama \n", from_chat("a", 2), at(10))
        .unwrap();
    let d = log.get(&id).unwrap();
    assert_eq!(d.text, "Ficamos em Alfama");
    assert_eq!((d.status, &d.by), (Status::Active, &DecidedBy::Person));
    assert_eq!(d.decided_at, at(10));
    assert!(id.starts_with('d') && id.len() == 8, "{id}");
    assert!(log.add("   ", None, at(10)).is_err());
}

#[test]
fn a_proposal_waits_and_becomes_active_only_when_accepted() {
    let mut log = Log::default();
    let model = Some("anthropic/claude-haiku-5-5".to_string());
    let id = log
        .propose(
            "Ficamos em Alfama",
            from_chat("a", 2),
            model.clone(),
            at(10),
        )
        .unwrap();
    assert_eq!(log.get(&id).unwrap().status, Status::Proposed);
    assert!(log.active().is_empty());
    assert!(decisions_section(&log, DECISIONS_BUDGET).is_none());
    // The same text, or another proposal from the same message, adds nothing.
    assert!(log
        .propose("ficamos em alfama.", from_chat("b", 4), None, at(10))
        .is_none());
    assert!(log
        .propose("Alugamos o T2", from_chat("a", 2), None, at(10))
        .is_none());
    // Accepted with the person's edit: active, dated then, still Cortex's suggestion.
    log.accept(&id, Some("Ficamos em Alfama, no T2"), at(11))
        .unwrap();
    let d = log.get(&id).unwrap();
    assert_eq!(d.status, Status::Active);
    assert_eq!(d.text, "Ficamos em Alfama, no T2");
    assert_eq!(d.decided_at, at(11));
    assert_eq!(d.by, DecidedBy::Cortex { model });
    // An active decision cannot be accepted or declined again.
    assert!(log.accept(&id, None, at(12)).is_err());
    assert!(log.decline(&id, at(12)).is_err());
}

#[test]
fn a_declined_proposal_is_not_proposed_again() {
    let mut log = Log::default();
    let id = log.propose("Vamos de comboio", None, None, at(10)).unwrap();
    log.decline(&id, at(10)).unwrap();
    assert_eq!(log.get(&id).unwrap().status, Status::Declined);
    assert!(log
        .propose("Vamos de comboio", None, None, at(11))
        .is_none());
    assert!(log.accept(&id, None, at(11)).is_err());
}

#[test]
fn too_many_proposals_wait() {
    let mut log = Log::default();
    for i in 0..MAX_PROPOSED {
        assert!(log
            .propose(&format!("Option {i}"), None, None, at(10))
            .is_some());
    }
    assert!(log.propose("One more", None, None, at(10)).is_none());
}

#[test]
fn replacing_supersedes_and_links_the_newer_decision() {
    let mut log = Log::default();
    let old = log
        .add("Ficamos em Alfama", from_chat("a", 2), at(10))
        .unwrap();
    let new = log.replace(&old, "Ficamos na Graça", at(12)).unwrap();
    let (o, n) = (log.get(&old).unwrap(), log.get(&new).unwrap());
    assert_eq!(o.status, Status::Superseded);
    assert_eq!(o.superseded_by.as_deref(), Some(new.as_str()));
    assert_eq!(n.status, Status::Active);
    assert_eq!(n.source, o.source);
    // A superseded decision cannot be replaced or withdrawn again.
    assert!(log.replace(&old, "Ficamos em Belém", at(13)).is_err());
    assert!(log.withdraw(&old, at(13)).is_err());
    assert_eq!(
        log.active()
            .iter()
            .map(|d| d.text.as_str())
            .collect::<Vec<_>>(),
        ["Ficamos na Graça"]
    );
}

#[test]
fn withdrawing_takes_a_decision_out_of_force() {
    let mut log = Log::default();
    let id = log.add("Ficamos em Alfama", None, at(10)).unwrap();
    log.withdraw(&id, at(11)).unwrap();
    assert_eq!(log.get(&id).unwrap().status, Status::Withdrawn);
    assert!(log.active().is_empty());
    assert!(log.withdraw(&id, at(12)).is_err());
    assert!(log.withdraw("nope", at(12)).is_err());
    // A withdrawn text may be proposed again: it is no longer in force.
    assert!(log
        .propose("Ficamos em Alfama", None, None, at(12))
        .is_some());
}

#[test]
fn the_prompt_has_only_active_decisions_newest_first_with_their_tags() {
    let mut log = Log::default();
    let active = log
        .add("Ficamos em Alfama", from_chat("a", 2), at(10))
        .unwrap();
    let newer = log.add("Orçamento de 2000 €", None, at(12)).unwrap();
    log.propose("Vamos de comboio", None, None, at(11));
    let old = log.add("Ficamos em Belém", None, at(9)).unwrap();
    log.replace(&old, "Ficamos perto do rio", at(9)).unwrap();
    let gone = log.add("Jantar no Ramiro", None, at(9)).unwrap();
    log.withdraw(&gone, at(9)).unwrap();
    let (text, shown) = decisions_section(&log, DECISIONS_BUDGET).unwrap();
    assert_eq!(shown, 3);
    assert!(text.contains(&format!(
        "[decision: {active}] Ficamos em Alfama (2026-12-10, chat \"Viagem\")"
    )));
    assert!(text.find(&newer).unwrap() < text.find(&active).unwrap());
    for absent in ["comboio", "Belém", "Ramiro"] {
        assert!(!text.contains(absent), "{absent} in {text}");
    }
}

#[test]
fn the_section_keeps_its_budget_and_counts_the_rest() {
    let mut log = Log::default();
    for i in 0..60 {
        log.add(
            &format!("Decision number {i}: {}", "word ".repeat(30)),
            None,
            at(10),
        )
        .unwrap();
    }
    let (text, shown) = decisions_section(&log, DECISIONS_BUDGET).unwrap();
    assert!(tokens(&text) <= DECISIONS_BUDGET);
    assert!(shown < 60);
    assert!(text.contains(&format!("({} more decisions are not shown.)", 60 - shown)));
}
