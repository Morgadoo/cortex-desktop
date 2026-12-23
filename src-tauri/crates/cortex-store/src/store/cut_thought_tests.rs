//! The thought of a reply that was cut follows its exchange when the chat is edited.

use super::*;

fn thought(text: &str) -> CutThought {
    CutThought {
        text: text.into(),
        ms: Some(4_000),
    }
}

/// Three messages of the person: the first and the last were stopped while the model thought.
fn chat() -> Conversation {
    let mut c = Conversation::new("m".into(), None, None);
    c.messages = vec![
        Message::user("one"),
        Message::user("two"),
        Message::assistant("Two."),
        Message::user("three"),
    ];
    c.cut_thoughts = vec![(1, thought("about one")), (4, thought("about three"))];
    c
}

/// Each turn as its role and the thoughts in it.
fn shown(c: &Conversation) -> Vec<(&'static str, Vec<String>)> {
    let thoughts = |turn: &Turn| {
        let parts = turn.parts.iter().filter_map(|part| match part {
            Part::Reasoning { text, .. } => Some(text.clone()),
            _ => None,
        });
        parts.collect()
    };
    turns(c).iter().map(|t| (t.role, thoughts(t))).collect()
}

#[test]
fn it_stands_under_the_message_it_was_for() {
    let one = ("assistant", vec!["about one".to_string()]);
    let three = ("assistant", vec!["about three".to_string()]);
    let user = ("user", vec![]);
    let two = ("assistant", vec![]);
    let all = [&user, &one, &user, &two, &user, &three];
    assert_eq!(shown(&chat()).iter().collect::<Vec<_>>(), all);

    let mut c = chat();
    delete_exchange(&mut c, 0).unwrap();
    let left = [&user, &two, &user, &three];
    assert_eq!(shown(&c).iter().collect::<Vec<_>>(), left);
    let mut c = chat();
    delete_exchange(&mut c, 3).unwrap();
    assert_eq!(shown(&c).len(), 4);
    let mut c = chat();
    delete_exchange(&mut c, 1).unwrap();
    let left = [&user, &one, &user, &three];
    assert_eq!(shown(&c).iter().collect::<Vec<_>>(), left);
    let mut c = chat();
    branch_copy(&mut c, Some(2), false).unwrap();
    let left = [&user, &one, &user, &two];
    assert_eq!(shown(&c).iter().collect::<Vec<_>>(), left);
}

#[test]
fn a_chat_from_before_has_none_and_reads_as_it_was() {
    let mut c = chat();
    c.cut_thoughts.clear();
    let text = serde_json::to_string(&c).unwrap();
    assert!(!text.contains("cutThoughts"), "{text}");
    let back: Conversation = serde_json::from_str(&text).unwrap();
    assert!(back.cut_thoughts.is_empty());
}
