#[test]
fn history_snapshot_detects_an_edit_without_a_new_timestamp() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = Conversation::new("chat".into(), None, None);
    c.messages.push(Message::user("one"));
    save_conversation(dir.path(), &c).unwrap();
    let snapshot = || history_snapshot(dir.path(), "chat").unwrap();
    let (original, revision) = snapshot();
    assert_eq!(snapshot().1, revision);
    c.messages[0] = Message::user("two");
    save_conversation(dir.path(), &c).unwrap();
    let (edited, next) = snapshot();
    assert_eq!(original.updated_at, edited.updated_at);
    assert_ne!(next, revision);
    assert_eq!(edited.messages, c.messages);
}

#[test]
fn history_pages_keep_exchanges_and_original_indices() {
    let mut c = Conversation::new("chat".into(), None, None);
    assert_eq!(page(&mut view(&c), 0), None);
    for _ in 0..65 {
        c.messages
            .extend([Message::user("ask"), Message::assistant("reply")]);
    }
    c.messages.push(Message::user("latest"));
    let mut before = 0;
    for (first, end) in [(70, 131), (10, 70), (0, 10)] {
        let mut v = view(&c);
        let cursor = page(&mut v, before);
        assert_eq!(cursor, (first > 0).then_some(first));
        assert!(v.turns.iter().map(|t| t.index).eq(first..end));
        before = first;
    }
}

#[test]
fn an_exchange_is_deleted_with_its_reply() {
    let mut c = Conversation::new("c".into(), None, None);
    c.messages = vec![
        Message::user("one"),
        Message::assistant("1"),
        Message::user("two"),
        Message::assistant("2"),
        Message::user("three"),
        Message::assistant("3"),
    ];
    let now = Utc::now();
    c.times = vec![(0, now), (1, now), (2, now), (3, now), (4, now), (5, now)];
    c.ratings = vec![(3, 1), (5, -1)];
    delete_exchange(&mut c, 2).unwrap();
    assert_eq!(c.messages.len(), 4);
    assert_eq!(
        cortex_kernel::context::message_text(&c.messages[2]),
        "three"
    );
    assert_eq!(
        c.ratings,
        vec![(3, -1)],
        "the deleted reply's rating goes, later ones move back"
    );
    assert_eq!(
        c.times.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
        vec![0, 1, 2, 3]
    );
    assert!(
        delete_exchange(&mut c, 1).is_err(),
        "only typed messages start an exchange"
    );
    // The last exchange can go too.
    delete_exchange(&mut c, 2).unwrap();
    assert_eq!(c.messages.len(), 2);
}

#[test]
fn a_box_is_ticked_in_its_own_answer_and_nothing_else_changes() {
    let list = "- [ ] milk\n- [x] bread";
    let mut c = Conversation::new("c".into(), None, None);
    c.messages = vec![
        Message::user("a list"),
        Message::assistant(list),
        Message::user("again"),
        Message::assistant(list),
    ];
    let said = |c: &Conversation, at: usize| cortex_kernel::context::message_text(&c.messages[at]);
    tick(&mut c, 3, list, "- [x] milk\n- [x] bread").unwrap();
    assert_eq!(said(&c, 3), "- [x] milk\n- [x] bread");
    assert_eq!(said(&c, 1), list);
    // The text seen is no longer the saved one, and what is not a box.
    assert!(tick(&mut c, 3, list, "- [ ] milk\n- [ ] bread").is_err());
    for other in [
        "- [ ] silk\n- [x] bread",
        "- [x] milk\n- [ ] bread",
        "- [y] milk\n- [x] bread",
        "- [x] milk\n- [x] bread!",
        list,
    ] {
        assert!(tick(&mut c, 1, list, other).is_err(), "{other}");
    }
    assert!(tick(&mut c, 9, "a", "b").is_err());
    assert_eq!(said(&c, 1), list);
}

#[test]
fn messages_are_rewritten_without_a_new_reply() {
    use rig_core::completion::message::AssistantContent;
    let mut c = Conversation::new("c".into(), None, None);
    let tool_turn = Message::Assistant(rig_core::completion::message::AssistantMessage::new(vec![
        AssistantContent::tool_call(
            "t1",
            rig_core::completion::message::ToolName::new("web_search").unwrap(),
            serde_json::json!({ "query": "x" }),
        ),
    ]));
    c.messages = vec![
        Message::user("what is 2+2?"),
        tool_turn,
        Message::assistant("five"),
        Message::user("thanks"),
    ];
    rewrite_message(&mut c, 0, "what is 2+3?").unwrap();
    assert_eq!(
        cortex_kernel::context::message_text(&c.messages[0]),
        "what is 2+3?"
    );
    // Editing an answer changes its final text and keeps the tool step before it.
    rewrite_message(&mut c, 2, "Four.").unwrap();
    assert_eq!(
        cortex_kernel::context::message_text(&c.messages[2]),
        "Four."
    );
    assert!(
        matches!(&c.messages[1], Message::Assistant(a) if matches!(a.content[0], AssistantContent::ToolCall(_)))
    );
    assert_eq!(c.messages.len(), 4);
    assert!(rewrite_message(&mut c, 3, "  ").is_err());
    assert!(rewrite_message(&mut c, 9, "x").is_err());
}

#[test]
fn bookmarks_keep_a_snippet_and_follow_deletions() {
    let mut c = Conversation::new("c".into(), None, None);
    c.messages = vec![
        Message::user("one"),
        Message::assistant("**First** answer"),
        Message::user("two"),
        Message::assistant("Second answer"),
    ];
    set_bookmark(&mut c, 3, true).unwrap();
    set_bookmark(&mut c, 1, true).unwrap();
    assert_eq!(
        c.bookmarks,
        vec![
            (1, "First answer".to_string()),
            (3, "Second answer".to_string())
        ]
    );
    assert!(set_bookmark(&mut c, 7, true).is_err());
    delete_exchange(&mut c, 0).unwrap();
    assert_eq!(
        c.bookmarks,
        vec![(1, "Second answer".to_string())],
        "the deleted answer's bookmark goes, the later one moves back"
    );
    set_bookmark(&mut c, 1, false).unwrap();
    assert!(c.bookmarks.is_empty());
}

#[test]
fn branches_keep_what_was_asked_for() {
    let mut c = Conversation::new("c".into(), None, None);
    c.messages = vec![
        Message::user(
            "Summarise this\n\n<attachment name=\"notes.txt\">\nsecret plans\n</attachment>",
        ),
        Message::assistant("A summary."),
        Message::user("two"),
        Message::assistant("2"),
    ];
    c.ratings = vec![(1, 1), (3, -1)];
    c.bookmarks = vec![(3, "2".into())];
    c.run_start = Some(RunStart {
        attribution: None,
        model: "first".into(),
        effort: Speed::Think,
        place: RunPlace::Machine,
    });
    let mut upto = c.clone();
    branch_copy(&mut upto, Some(1), false).unwrap();
    assert!(upto.run_start.is_none());
    assert_eq!(upto.messages.len(), 2);
    assert_eq!(
        (upto.ratings.clone(), upto.bookmarks.len()),
        (vec![(1, 1)], 0),
        "notes on later messages go with them"
    );
    assert!(cortex_kernel::context::message_text(&upto.messages[0]).contains("secret plans"));
    let mut bare = c.clone();
    branch_copy(&mut bare, None, true).unwrap();
    assert_eq!(bare.messages.len(), 4);
    assert_eq!(
        cortex_kernel::context::message_text(&bare.messages[0]),
        "Summarise this"
    );
    assert!(branch_copy(&mut c.clone(), Some(9), false).is_err());
}

#[test]
fn chat_settings_fall_back_to_the_defaults() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(chat_defaults(dir.path()), ChatParams::default());
    let saved = save_chat_defaults(
        dir.path(),
        ChatParams {
            temperature: Some(5.0),
            top_p: Some(0.9),
            instructions: "x".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        (saved.temperature, saved.top_p, saved.instructions.as_str()),
        (Some(2.0), Some(0.9), ""),
        "clamped, and no instructions in defaults"
    );
    let own = ChatParams {
        temperature: Some(0.2),
        ..Default::default()
    };
    let effective = own.or_defaults(&chat_defaults(dir.path()));
    assert_eq!(
        (effective.temperature, effective.top_p),
        (Some(0.2), Some(0.9)),
        "a chat's own value wins; unset ones come from the defaults"
    );
}

#[test]
fn tags_are_cleaned() {
    let tags = clean_tags(&["#Work".into(), " work ".into(), "".into(), "Q4 plan".into()]);
    assert_eq!(tags, ["work", "q4 plan"]);
}

#[test]
fn regenerated_answers_are_kept_as_versions() {
    let mut c = Conversation::new("v".into(), None, None);
    c.messages.push(Message::user("Q"));
    c.messages.push(Message::assistant("A1"));
    let text = |c: &Conversation| match c.messages.last() {
        Some(Message::Assistant(a)) => match a.content.first() {
            Some(rig_core::completion::message::AssistantContent::Text(t)) => t.text.clone(),
            _ => String::new(),
        },
        _ => String::new(),
    };
    // Regenerate twice: keep the answer, then a new one is written.
    keep_branch(&mut c, 0, "answer");
    c.messages.truncate(1);
    c.messages.push(Message::assistant("A2"));
    keep_branch(&mut c, 0, "answer");
    c.messages.truncate(1);
    c.messages.push(Message::assistant("A3"));
    let v = view(&c).versions[0].clone();
    assert_eq!((v.current, v.total), (2, 3));
    select_version(&mut c, 0, 0).unwrap();
    assert_eq!(text(&c), "A1");
    select_version(&mut c, 0, 1).unwrap();
    assert_eq!(text(&c), "A2");
    assert!(select_version(&mut c, 0, 7).is_err());
    assert_eq!(text(&c), "A2", "a bad index leaves the answer as it was");
    // Every version's answer, in switcher order, to compare.
    let from = view(&c).versions[0].from;
    assert_eq!(version_texts(&c, from).unwrap(), ["A1", "A2", "A3"]);
    // Versions saved in the old single-point format compare the same way.
    let mut old = c.clone();
    old.branches.clear();
    old.messages = vec![Message::user("Q"), Message::assistant("B2")];
    old.versions = Some(Versions {
        from: 0,
        others: vec![vec![Message::assistant("B1")]],
        current: 1,
        ..Default::default()
    });
    let from = view(&old).versions[0].from;
    assert_eq!(version_texts(&old, from).unwrap(), ["B1", "B2"]);
    select_version(&mut c, 0, 2).unwrap();
    assert_eq!(text(&c), "A3");
    // The branch point survives later messages; they belong to the branch showing.
    c.messages.push(Message::user("Next"));
    c.messages.push(Message::assistant("N1"));
    select_version(&mut c, 0, 0).unwrap();
    assert_eq!(c.messages.len(), 2, "branch A1 had no follow-up");
    select_version(&mut c, 0, 2).unwrap();
    assert_eq!(text(&c), "N1", "the follow-up came back with its branch");

    // Editing an earlier message branches there and keeps the old continuation.
    keep_branch(&mut c, 2, "prompt");
    c.messages.truncate(2);
    c.messages.push(Message::user("Next, edited"));
    c.messages.push(Message::assistant("E1"));
    // Both branch points are live now: the answer to Q, and the edited follow-up.
    let views = view(&c).versions;
    assert_eq!(views.len(), 2);
    let v = &views[1];
    assert_eq!(
        (v.from, v.kind.as_str(), v.current, v.total),
        (2, "prompt", 1, 2)
    );
    select_version(&mut c, 2, 0).unwrap();
    assert_eq!(text(&c), "N1");
    select_version(&mut c, 2, 1).unwrap();
    assert_eq!(text(&c), "E1");

    // A tree: switching the first answer away stores the edit branch inside it, and
    // switching back brings both the follow-up and its own branch point back.
    select_version(&mut c, 0, 0).unwrap();
    assert_eq!(c.messages.len(), 2);
    assert_eq!(
        view(&c).versions.len(),
        1,
        "the inner branch point left with its branch"
    );
    select_version(&mut c, 0, 2).unwrap();
    assert_eq!(text(&c), "E1");
    let views = view(&c).versions;
    assert_eq!(views.len(), 2, "the inner branch point came back");
    select_version(&mut c, 2, 0).unwrap();
    assert_eq!(text(&c), "N1");
}

#[test]
fn old_single_branch_points_still_load() {
    let mut c = Conversation::new("o".into(), None, None);
    c.messages.push(Message::user("Q"));
    c.messages.push(Message::assistant("A2"));
    // Saved before branching: the branch held answers after prompt 0.
    c.versions = Some(Versions {
        from: 0,
        kind: String::new(),
        others: vec![vec![Message::assistant("A1")]],
        nested: vec![],
        current: 1,
    });
    let v = view(&c).versions;
    assert_eq!((v[0].from, v[0].total), (1, 2));
    select_version(&mut c, 1, 0).unwrap();
    assert_eq!(c.messages.len(), 2);
    assert!(c.versions.is_none() && c.branches.len() == 1);
}

use super::*;
use rig_core::completion::message::{AssistantMessage, CallId, ToolName};

fn tool_call_message(id: &str, name: &str) -> Message {
    Message::Assistant(AssistantMessage::new(vec![AssistantContent::tool_call(
        id,
        ToolName::new(name).unwrap(),
        serde_json::json!({ "path": "/tmp" }),
    )]))
}

#[test]
fn ids_must_be_safe_file_names() {
    assert!(valid_id("8f2c-11aa_x"));
    assert!(!valid_id("../etc"));
    assert!(!valid_id(""));
    assert!(!valid_id("a/b"));
}

#[test]
fn conversations_round_trip_and_list_newest_first() {
    let dir = tempfile::tempdir().unwrap();
    let mut older = Conversation::new("a".into(), None, None);
    older.messages.push(Message::user("hi"));
    older.updated_at = Utc::now() - chrono::Duration::hours(1);
    save_conversation(dir.path(), &older).unwrap();
    let mut newer = Conversation::new("b".into(), None, None);
    newer.title = "Second".into();
    save_conversation(dir.path(), &newer).unwrap();

    let list = list_conversations(dir.path());
    assert_eq!(
        list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        ["b", "a"]
    );
    assert_eq!(list[1].title, "New chat");
    let loaded = load_conversation(dir.path(), "a").unwrap();
    assert_eq!(loaded.messages, older.messages);

    delete_conversation(dir.path(), "a").unwrap();
    assert_eq!(list_conversations(dir.path()).len(), 1);
}

#[test]
fn tool_results_fold_into_the_assistant_turn() {
    let mut c = Conversation::new("c".into(), None, None);
    c.messages.push(Message::user("list files"));
    c.messages
        .push(tool_call_message("call_1", "filesystem__list"));
    c.messages.push(Message::tool_result(
        CallId::from_wire("call_1"),
        ToolName::new("filesystem__list").unwrap(),
        "a.txt",
    ));
    c.messages.push(Message::assistant("There is one file."));

    let turns = turns(&c);
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[0].role, "user");
    assert_eq!(turns[1].role, "assistant");
    assert_eq!(turns[1].index, 3);
    match &turns[1].parts[0] {
        Part::Tool { name, output, .. } => {
            assert_eq!(name, "filesystem__list");
            assert_eq!(output.as_deref(), Some("a.txt"));
        }
        other => panic!("expected a tool part, got {other:?}"),
    }
    assert_eq!(
        turns[1].parts[1],
        Part::Text {
            text: "There is one file.".into()
        }
    );
}

#[test]
fn deleting_exchanges_keeps_the_rest_in_place() {
    let mut c = Conversation::new("d".into(), None, None);
    for (q, a) in [("Q1", "A1"), ("Q2", "A2"), ("Q3", "A3")] {
        c.messages.push(Message::user(q));
        c.messages.push(Message::assistant(a));
    }
    let now = Utc::now();
    c.times = (0..6).map(|i| (i, now)).collect();
    c.ratings = vec![(1, 1), (5, -1)];
    c.bookmarks = vec![(5, "A3".into())];
    // A regenerated third answer: its branch point sits after the deleted exchange.
    keep_branch(&mut c, 4, "answer");
    c.messages.truncate(5);
    c.messages.push(Message::assistant("A3b"));
    // Deleting the first exchange by its answer's index, and asking twice for it, deletes it once.
    assert_eq!(delete_exchanges(&mut c, &[1, 0]).unwrap(), 1);
    let texts: Vec<String> = turns(&c)
        .iter()
        .map(|t| match &t.parts[0] {
            Part::Text { text } => text.clone(),
            _ => String::new(),
        })
        .collect();
    assert_eq!(texts, ["Q2", "A2", "Q3", "A3b"]);
    assert_eq!(c.ratings, vec![(3, -1)]);
    assert_eq!(c.bookmarks[0].0, 3);
    assert_eq!(c.times.len(), 4);
    // The branch point moved with its answer: switching still works.
    let v = view(&c).versions[0].clone();
    assert_eq!(v.from, 2);
    select_version(&mut c, v.from, 0).unwrap();
    assert!(
        matches!(&c.messages[3], Message::Assistant(a) if matches!(a.content.first(), Some(AssistantContent::Text(t)) if t.text == "A3"))
    );
    // Deleting the exchange the branch point is in drops it.
    assert_eq!(delete_exchanges(&mut c, &[3]).unwrap(), 1);
    assert!(c.branches.is_empty());
    assert_eq!(c.messages.len(), 2);
    assert!(delete_exchanges(&mut c, &[9]).is_err());
}

/// A note made after the last answer (a skill an agent learned from it) is shown at the end of
/// that answer, not lost because no message comes after it.
#[test]
fn a_notice_after_the_last_answer_closes_it() {
    let mut c = Conversation::new("c".into(), None, None);
    c.messages = vec![Message::user("compare prices"), Message::assistant("Lidl")];
    c.notices = vec![
        (1, "Routed to Researcher.".into()),
        (
            2,
            "Researcher learned a skill from this work: /price-check.".into(),
        ),
    ];
    let shown = turns(&c);
    assert_eq!(shown.len(), 2);
    let notices: Vec<&str> = shown[1]
        .parts
        .iter()
        .filter_map(|p| match p {
            Part::Notice { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        notices,
        [
            "Routed to Researcher.",
            "Researcher learned a skill from this work: /price-check."
        ]
    );
    assert!(matches!(shown[1].parts.last(), Some(Part::Notice { .. })));
    // It stays there once the person writes again.
    c.messages.push(Message::user("and the milk?"));
    c.messages.push(Message::assistant("Aldi"));
    let later = turns(&c);
    assert_eq!((later[1].parts.len(), later.len()), (3, 4));
    assert!(matches!(later[1].parts.last(), Some(Part::Notice { .. })));
    // While a turn runs (the last message is the user's), its note is left to the live turn.
    let mut running = Conversation::new("r".into(), None, None);
    running.messages = vec![Message::user("compare prices")];
    running.notices = vec![(1, "Routed to Researcher.".into())];
    assert!(turns(&running)
        .iter()
        .all(|t| t.parts.iter().all(|p| !matches!(p, Part::Notice { .. }))));
}

/// The receipt of an app that was tried as it was saved comes with a picture.
#[test]
fn a_picture_beside_a_result_leaves_its_words_as_they_are() {
    use rig_core::completion::message::ToolResultContent;
    let picture = || ToolResultContent::image_base64("AQID", None, None);
    let receipt = r#"{"id":"a","version":1}"#;
    let both = [ToolResultContent::text(receipt), picture()];
    assert_eq!(rendering::result_text(&both), receipt);
    assert_eq!(rendering::result_text(&[picture()]), "[non-text result]");
}

/// A note made while a tool ran stands at the tool's result, which is no turn of its own.
#[test]
fn a_notice_made_while_a_tool_ran_shows_in_that_reply() {
    use rig_core::completion::message::{ToolCall, ToolFunction, ToolName, ToolResultContent};
    let name = ToolName::new("bash__run").unwrap();
    let call = ToolCall::from_wire("a", ToolFunction::new(name, serde_json::json!({})));
    let result = call.result(vec![ToolResultContent::text("ok")]);
    let mut c = Conversation::new("c".into(), None, None);
    let mut asks = Message::assistant("One moment.");
    if let Message::Assistant(reply) = &mut asks {
        reply.content.push(AssistantContent::ToolCall(call));
    }
    c.messages = vec![
        Message::user("run it"),
        asks,
        Message::tool_results(vec![result]),
        Message::assistant("Done."),
    ];
    c.notices = vec![(2, "Allowed automatically: it only reads".into())];
    let shown = turns(&c);
    assert_eq!(shown.len(), 2);
    let kinds = shown[1].parts.iter().map(|part| match part {
        Part::Text { .. } => "text",
        Part::Tool { .. } => "tool",
        Part::Notice { .. } => "notice",
        _ => "other",
    });
    let kinds: Vec<&str> = kinds.collect();
    assert_eq!(kinds, ["text", "tool", "notice", "text"]);
    assert_eq!(shown[1].at.len(), 4);
}

#[test]
fn a_project_can_link_and_unlink_a_board_across_reloads() {
    let dir = tempfile::tempdir().unwrap();
    write_json(
        &projects_path(dir.path()),
        &serde_json::json!([{"id":"p1","name":"Draft","libraryId":"lib1"}]),
    )
    .unwrap();
    let original = load_projects(dir.path());
    assert!(original[0].repo_ids.is_empty());
    let mut linked = original.clone();
    linked[0].repo_ids.push("repo2".into());
    save_projects(dir.path(), &linked).unwrap();
    let mut reopened = load_projects(dir.path());
    assert_eq!(reopened, linked);
    reopened[0].repo_ids.clear();
    save_projects(dir.path(), &reopened).unwrap();
    assert_eq!(load_projects(dir.path()), original);
}

#[test]
fn a_projects_sources_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let added = "2026-12-16T10:00:00Z".parse::<DateTime<Utc>>().unwrap();
    let source = |kind, target: &str, name: &str| ProjectSource {
        kind,
        target: target.into(),
        name: name.into(),
        added,
    };
    let project = Project {
        id: "p1".into(),
        name: "AI Act".into(),
        instructions: String::new(),
        tone: String::new(),
        icon: String::new(),
        library_id: None,
        repo_ids: vec![],
        agent_ids: vec![],
        share_mode: ShareMode::Cards,
        sources: vec![
            source(ProjectSourceKind::Folder, "/home/ana/act", "Drafts"),
            source(ProjectSourceKind::Library, "lib1", ""),
            source(
                ProjectSourceKind::Link,
                "https://eur-lex.europa.eu",
                "EUR-Lex",
            ),
        ],
    };
    save_projects(dir.path(), std::slice::from_ref(&project)).unwrap();
    assert_eq!(load_projects(dir.path()), vec![project]);
    // A project written before the field existed reads with none.
    let path = projects_path(dir.path());
    std::fs::write(&path, r#"[{"id":"p2","name":"Old"}]"#).unwrap();
    assert!(load_projects(dir.path())[0].sources.is_empty());
    let json = serde_json::to_string(&load_projects(dir.path())).unwrap();
    assert!(json.contains(r#""sources":[]"#));
}

#[test]
fn saving_a_chat_with_widgets_repairs_a_truncated_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = Conversation::new("w".into(), None, None);
    c.messages.push(tool_call_message("call_w", "show"));
    c.widgets.push(WidgetRecord {
        call_id: "call_w".into(),
        at: Utc::now(),
        v: 1,
        state: None,
    });
    save_conversation(dir.path(), &c).unwrap();
    std::fs::write(
        conversation_path(dir.path(), &c.id).unwrap(),
        r#"{"widgets":["#,
    )
    .unwrap();
    save_conversation(dir.path(), &c).unwrap();
    let healed = load_conversation(dir.path(), &c.id).unwrap();
    assert_eq!(healed.widgets, c.widgets);
    assert_eq!(healed.messages.len(), 1);
}

/// Answer widgets (change `answer-widgets-core`): a chat saved before them loads as it was, and
/// a widget's record reaches the page on its `show` call, without a new conversation format.
#[test]
fn chats_from_before_widgets_load_and_records_reach_the_tool_part() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = Conversation::new("w".into(), None, None);
    c.messages.push(Message::user("a chart, please"));
    c.messages.push(tool_call_message("call_w", "show"));
    c.messages.push(Message::tool_result(
        CallId::from_wire("call_w"),
        ToolName::new("show").unwrap(),
        "Shown: bar chart.",
    ));
    // Nothing to write while there are no widgets: an old chat's file keeps its shape.
    let plain = serde_json::to_value(&c).unwrap();
    assert!(plain.get("widgets").is_none());
    assert_eq!(c.schema, SCHEMA, "the conversation format does not change");

    // A file written before widgets existed, as plain JSON.
    let folder = dir.path().join("chat").join("conversations");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("w.json"), plain.to_string()).unwrap();
    let old = load_conversation(dir.path(), "w").unwrap();
    assert!(old.widgets.is_empty());
    let tool = |c: &Conversation| match &turns(c)[1].parts[0] {
        Part::Tool { widget, .. } => widget.clone(),
        other => panic!("expected the show call, got {other:?}"),
    };
    assert_eq!(tool(&old), None);

    // A newer record, with a field this build does not know, still loads.
    let mut with = plain.clone();
    with["widgets"] = serde_json::json!([{
        "callId": "call_w", "v": 1, "at": "2026-12-18T10:00:00Z",
        "state": { "status": "paused", "leftMs": 1000 }, "later": true
    }]);
    std::fs::write(folder.join("w.json"), with.to_string()).unwrap();
    let new = load_conversation(dir.path(), "w").unwrap();
    let record = tool(&new).expect("the record is on its call");
    assert_eq!((record.call_id.as_str(), record.v), ("call_w", 1));
    assert_eq!(record.state.unwrap()["status"], "paused");

    // And it round-trips through a save.
    save_conversation(dir.path(), &new).unwrap();
    assert_eq!(
        load_conversation(dir.path(), "w").unwrap().widgets,
        new.widgets
    );
}

#[test]
fn a_worker_id_is_a_valid_id_that_leads_back_to_its_chat() {
    // A chat id the window makes (a uuid): the worker's id used to be 76 characters, past the
    // 64 a conversation file name may have, and every `delegate` worker failed at once.
    let parent = "1f71b68f-115a-4aa2-b11b-229a06748d08";
    let id = worker_id(parent);
    assert!(valid_id(&id), "{id}");
    assert_ne!(
        id,
        worker_id(parent),
        "each worker gets its own conversation"
    );
    assert_eq!(owner_chat(&id), parent);
    assert_eq!(owner_chat(parent), parent, "a chat is its own owner");
    assert_eq!(owner_chat("notes-worker-plan"), "notes-worker-plan");
    // A parent too long for the suffix still gives a worker a valid id, owned by itself.
    let long = "a".repeat(64);
    let id = worker_id(&long);
    assert!(valid_id(&id) && id.starts_with("worker-"), "{id}");
    assert_eq!(owner_chat(&id), id);
}

#[test]
fn conversations_before_loop_stops_still_load() {
    let mut old = serde_json::to_value(Conversation::new("old".into(), None, None)).unwrap();
    assert!(old.as_object_mut().unwrap().remove("limitStop").is_some());
    let chat: Conversation = serde_json::from_value(old).unwrap();
    assert_eq!(chat.limit_stop, None);
    let stop: LimitStop = serde_json::from_str(r#"{"limit":"cost","at":2}"#).unwrap();
    assert_eq!(stop.limit, TurnLimit::Cost);
}

#[test]
fn how_a_turn_ended_is_kept_while_its_message_has_no_answer() {
    let failed = || Unanswered::Failed {
        message: "no connection".into(),
        models: vec!["openai/test-model".into()],
    };
    let mut c = Conversation::new("u".into(), None, None);
    // A turn refused before it started leaves nothing.
    c.messages = vec![Message::user("one"), Message::assistant("1")];
    assert!(!c.turn_ended(failed()));
    assert_eq!(c.unanswered(), None);
    // Until the turn says how it ended, Cortex closed in the middle of it.
    c.messages.push(Message::user("two"));
    c.turn_starts();
    assert_eq!(c.unanswered(), Some(&Unanswered::Closed));
    assert!(c.turn_ended(failed()));
    assert_eq!(view(&c).unanswered, Some(failed()));
    // The next send was refused at once: the reason of the turn that ran stays.
    assert!(!c.turn_ended(Unanswered::Stopped));
    // It is still there on disk, and after an earlier exchange is deleted.
    let mut c: Conversation = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    delete_exchange(&mut c, 0).unwrap();
    assert_eq!(c.messages.len(), 1);
    assert_eq!(c.unanswered(), Some(&failed()));
    // An answer ends it, and so does deleting the message.
    let mut answered = c.clone();
    answered.messages.push(Message::assistant("2"));
    assert_eq!(answered.unanswered(), None);
    delete_exchange(&mut c, 0).unwrap();
    assert_eq!(c.unanswered(), None);
    // Failing after some words is no answer either; stopped after some, they are the answer.
    let said = |how| {
        let mut c = Conversation::new("s".into(), None, None);
        c.messages.push(Message::user("three"));
        c.turn_starts();
        c.messages.push(Message::assistant("First"));
        c.turn_ended(how);
        c.unanswered().cloned()
    };
    assert_eq!(said(failed()), Some(failed()));
    assert_eq!(said(Unanswered::Stopped), None);
}

/// A reply that goes on after a failure stays one turn, and its parts say which message each is
/// from: the window draws the ones from before, and the live reply its own.
#[test]
fn the_parts_of_a_reply_that_went_on_say_which_message_they_are_from() {
    let mut c = Conversation::new("a".into(), None, None);
    c.messages = vec![
        Message::user("Plan it"),
        tool_call_message("call_1", "filesystem__list"),
        Message::tool_result(
            CallId::from_wire("call_1"),
            ToolName::new("filesystem__list").unwrap(),
            "a.txt",
        ),
    ];
    let from = c.messages.len();
    c.notices.push((from, "The backup model took over.".into()));
    let at = |c: &Conversation| turns(c).iter().map(|t| t.at.clone()).collect::<Vec<_>>();
    // The note waits for the reply it is about.
    assert_eq!(at(&c), [vec![0], vec![1, from]]);
    c.messages.push(Message::assistant("Done."));
    assert_eq!(at(&c), [vec![0], vec![1, from, from]]);
    for turn in turns(&c) {
        assert_eq!(turn.at.len(), turn.parts.len());
        assert!(turn.at.iter().all(|m| *m <= turn.index));
    }
}

#[test]
fn a_limit_stop_follows_its_answer_through_edits() {
    let stop = |at| LimitStop {
        limit: TurnLimit::Cost,
        at,
    };
    let mut c = Conversation::new("l".into(), None, None);
    c.messages = vec![
        Message::user("one"),
        Message::assistant("1"),
        Message::user("two"),
        Message::assistant("2"),
    ];
    // Deleting an earlier exchange moves the stop back with its answer.
    c.limit_stop = Some(stop(3));
    delete_exchange(&mut c, 0).unwrap();
    assert_eq!(c.limit_stop, Some(stop(1)));
    // Deleting the exchange it ended removes it.
    delete_exchange(&mut c, 0).unwrap();
    assert_eq!(c.limit_stop, None);
    // Switching to another version of the answer it ended removes it: the other version never
    // stopped at a limit, even when its last message has the same index.
    c.messages = vec![Message::user("Q"), Message::assistant("A1")];
    keep_branch(&mut c, 0, "answer");
    c.messages.truncate(1);
    c.messages.push(Message::assistant("A2"));
    c.limit_stop = Some(stop(1));
    select_version(&mut c, 0, 0).unwrap();
    assert_eq!(c.limit_stop, None);
}

#[test]
fn continuing_a_reply_is_not_shown_as_words_of_the_persons() {
    let mut c = Conversation::new("m".into(), None, None);
    c.messages = vec![
        Message::user("Write it"),
        Message::assistant("First half"),
        Message::user(NUDGE),
        Message::assistant("Second half"),
        Message::user(NUDGE),
    ];
    // Only what the person sent is dated: here the request, and the same words typed by them.
    c.times = vec![(0, Utc::now()), (4, Utc::now())];
    let shown = turns(&c);
    let roles: Vec<&str> = shown.iter().map(|t| t.role).collect();
    assert_eq!(roles, ["user", "assistant", "user"]);
    assert!(matches!(
        &shown[1].parts[..],
        [Part::Text { .. }, Part::Notice { text }, Part::Text { .. }] if text == "You continued"
    ));
    // Each part still says which message it came from, so the window cuts the reply in the right
    // place while the rest of it is being written.
    assert_eq!(shown[1].at, [1, 2, 3]);
}

#[test]
fn the_apps_own_check_is_never_shown_or_taken_as_words_of_the_persons() {
    let mut c = Conversation::new("m".into(), None, None);
    let check = format!("{APP_CHECK} by Cortex before this run ends.]\nThe task:\nWrite it");
    c.messages = vec![
        Message::user("Write it"),
        Message::assistant("Written."),
        Message::user(check.clone()),
        Message::assistant("Checked."),
    ];
    c.times = vec![(0, Utc::now()), (3, Utc::now())];
    let shown = turns(&c);
    let roles: Vec<&str> = shown.iter().map(|t| t.role).collect();
    assert_eq!(roles, ["user", "assistant"], "one question, one reply");
    assert!(matches!(
        &shown[1].parts[..],
        [Part::Text { .. }, Part::Notice { text }, Part::Text { .. }]
            if text == "Cortex asked for one more check before the end"
    ));
    // Writing the reply again starts from what the person asked, and deleting the exchange takes
    // the check with it.
    assert_eq!(last_prompt(&c), Some(0));
    assert!(delete_exchange(&mut c, 2).is_err());
    delete_exchange(&mut c, 0).unwrap();
    assert!(c.messages.is_empty());
    // The same words sent by the person are theirs.
    c.messages = vec![Message::assistant("Hello"), Message::user(check)];
    c.times = vec![(1, Utc::now())];
    assert_eq!(turns(&c)[1].role, "user");
}

/// Two exchanges, the first with a reply that went on after a failure (messages 0 to 3).
fn continued() -> Conversation {
    let mut c = Conversation::new("m".into(), None, None);
    c.messages = vec![
        Message::user("Write it"),
        Message::assistant("- [ ] first half"),
        Message::user(NUDGE),
        Message::assistant("Second half"),
        Message::user("Thanks"),
        Message::assistant("Any time"),
    ];
    c.times = [0, 3, 4, 5].map(|i| (i, Utc::now())).into();
    c
}

/// Deletes the exchange that went on by the messages `ticked`: only the other one stays, with its notes.
fn deleted_whole(ticked: &[usize]) {
    let mut c = continued();
    c.ratings = vec![(3, 1), (5, -1)];
    c.bookmarks = vec![(3, "Second half".into()), (5, "Any time".into())];
    // Another version of the second half, and one of the last answer.
    keep_branch(&mut c, 3, "answer");
    keep_branch(&mut c, 5, "answer");
    c.messages.push(Message::assistant("Any time, again"));
    c.messages.remove(5);
    assert_eq!(delete_exchanges(&mut c, ticked).unwrap(), 1, "{ticked:?}");
    let left = [
        Message::user("Thanks"),
        Message::assistant("Any time, again"),
    ];
    assert_eq!(c.messages, left, "{ticked:?}");
    assert_eq!(c.times.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(c.ratings, [(1, -1)]);
    assert_eq!(c.bookmarks, [(1, "Any time".to_string())]);
    assert_eq!(
        c.branches.iter().map(Versions::start).collect::<Vec<_>>(),
        [1]
    );
    select_version(&mut c, 1, 0).unwrap();
    assert_eq!(c.messages[1], Message::assistant("Any time"));
}

#[test]
fn deleting_the_question_takes_both_halves_of_a_reply_that_went_on() {
    deleted_whole(&[0]);
}

#[test]
fn deleting_by_a_reply_that_went_on_takes_its_question_too() {
    deleted_whole(&[3]);
    deleted_whole(&[0, 3]);
}

#[test]
fn what_is_around_a_reply_that_went_on_stays() {
    // The exchange after it goes alone, and a branch that ends with the reply keeps both halves.
    let mut c = continued();
    delete_exchange(&mut c, 4).unwrap();
    assert_eq!(c.messages, continued().messages[..4]);
    let mut c = continued();
    branch_copy(&mut c, Some(3), false).unwrap();
    assert_eq!(c.messages, continued().messages[..4]);
    delete_exchanges(&mut c, &[3]).unwrap();
    assert!(c.messages.is_empty());
}

#[test]
fn a_continue_that_the_person_sent_is_a_message_of_its_own() {
    let mut c = continued();
    c.times.push((2, Utc::now()));
    delete_exchange(&mut c, 0).unwrap();
    assert_eq!(c.messages, continued().messages[2..]);
    // Without a time it is one too when there is no reply before it, as the window shows it.
    let mut c = continued();
    c.messages.remove(1);
    c.times.clear();
    assert_eq!(turns(&c)[1].role, "user");
    delete_exchange(&mut c, 1).unwrap();
    assert_eq!(c.messages[0], Message::user("Write it"));
    assert_eq!(c.messages.len(), 3);
}

#[test]
fn a_box_above_the_place_where_a_reply_went_on_is_ticked() {
    let mut c = continued();
    tick(&mut c, 3, "- [ ] first half", "- [x] first half").unwrap();
    assert_eq!(c.messages[1], Message::assistant("- [x] first half"));
    // Not one of the exchange before.
    assert!(tick(&mut c, 5, "- [x] first half", "- [ ] first half").is_err());
}
