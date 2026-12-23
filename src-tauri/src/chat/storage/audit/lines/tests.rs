use super::*;
use crate::chat::audit::ModelUse;

fn chats() -> Chats {
    Chats {
        titles: HashMap::from([("c1".to_string(), "Budget".to_string())]),
    }
}

fn sent_entry(seq: u64, chat: &str, purpose: &str, run: Option<&str>) -> Entry {
    Entry {
        seq,
        model: Some(ModelUse::of("anthropic/claude-haiku", false)),
        run: run.map(str::to_string),
        files: Some(Vec::new()),
        ..Entry::new(Kind::Egress, Outcome::Sent, chat, purpose)
    }
}

fn search_entry(seq: u64, chat: &str, logged: bool) -> Entry {
    Entry {
        seq,
        arguments: r#"{"query":"train times"}"#.into(),
        run: Some("r1".into()),
        services_logged: logged,
        ..Entry::new(Kind::Tool, Outcome::Ok, chat, "web_search")
    }
}

fn service_entry(seq: u64, chat: &str, service: &str, run: Option<&str>) -> Entry {
    Entry {
        seq,
        arguments: service.into(),
        run: run.map(str::to_string),
        ..Entry::new(Kind::Egress, Outcome::Sent, chat, "web_search")
    }
}

#[test]
fn a_message_its_search_and_its_title_are_one_line() {
    let mut turn = sent_entry(1, "c1", "turn", Some("r1"));
    turn.files = Some(vec!["q1.csv".into()]);
    let entries = [
        turn,
        service_entry(2, "c1", "Bing", Some("r1")),
        search_entry(2, "c1", true),
        sent_entry(3, "c1", "turn", Some("r1")),
        sent_entry(4, "c1", "errand", None),
    ];
    let all = lines(&entries, &chats());
    assert_eq!(all.len(), 1, "{all:?}");
    let line = &all[0];
    assert_eq!(line.kind, ActivityKind::Message);
    assert_eq!(line.chat.as_deref(), Some("Budget"));
    assert_eq!(line.to.len(), 1);
    assert_eq!(line.files, ["q1.csv"]);
    assert_eq!(line.searches[0].words.as_deref(), Some("train times"));
    assert_eq!(line.searches[0].services, ["Bing"]);
}

/// One request of a message or a routine had the names of the chat's folder; its line says so.
#[test]
fn a_line_says_that_the_names_in_the_folder_were_sent() {
    let mut named = sent_entry(1, "c1", "turn", Some("r1"));
    named.folder_names = true;
    let plain = sent_entry(2, "c1", "turn", Some("r1"));
    let all = lines(&[named.clone(), plain.clone()], &chats());
    assert_eq!(all.len(), 1);
    assert!(all[0].folder_names);
    assert!(!lines(&[plain], &chats())[0].folder_names);

    let start = Entry {
        run: Some("task-1".into()),
        ..Entry::new(Kind::AgentRun, Outcome::Started, "c1", "Morning news")
    };
    let all = lines(&[start, named.clone()], &chats());
    assert_eq!(all[0].kind, ActivityKind::Routine);
    assert!(all[0].folder_names);

    // An entry without them is written as before, and one from before is read.
    let written = serde_json::to_value(&named).unwrap();
    assert_eq!(written["folderNames"], true);
    let mut old = written;
    old.as_object_mut().unwrap().remove("folderNames");
    assert!(!serde_json::from_value::<Entry>(old).unwrap().folder_names);
}

#[test]
fn a_routine_run_is_one_line_with_its_name() {
    let run = |seq, outcome| Entry {
        seq,
        run: Some("task-1".into()),
        ..Entry::new(Kind::AgentRun, outcome, "c1", "Morning news")
    };
    let entries = [
        run(1, Outcome::Started),
        sent_entry(2, "c1", "turn", Some("r1")),
        run(3, Outcome::Done),
        sent_entry(4, "c1", "turn", Some("r2")),
    ];
    let all = lines(&entries, &chats());
    assert_eq!(all.len(), 2);
    assert_eq!(all[1].routine.as_deref(), Some("Morning news"));
    assert_eq!(all[1].to.len(), 1);
    assert_eq!(all[0].kind, ActivityKind::Message);
}

#[test]
fn what_an_old_entry_did_not_record_is_said_so() {
    let mut old = sent_entry(1, "gone", "turn", Some("r1"));
    old.files = None;
    let entries = [old, search_entry(2, "gone", false)];
    let line = lines(&entries, &chats()).remove(0);
    assert!(line.files_unrecorded);
    assert!(!line.to[0].host_recorded);
    assert_eq!(line.chat, None);
    assert_eq!(line.searches[0].words, None);
    assert!(line.searches[0].services.is_empty());
}

#[test]
fn a_temporary_chat_has_no_title_and_no_words() {
    let mut turn = sent_entry(1, "c1", "turn", Some("r1"));
    turn.temporary = true;
    let mut search = search_entry(2, "c1", true);
    search.temporary = true;
    let asked = service_entry(2, "c1", "Bing", Some("r1"));
    let line = lines(&[turn, asked, search], &chats()).remove(0);
    assert!(line.temporary);
    assert_eq!(line.chat, None);
    assert_eq!(line.searches[0].words, None);
}

#[test]
fn a_search_that_reached_nobody_and_a_local_tool_make_no_claim() {
    let entries = [
        search_entry(1, "c1", true),
        Entry {
            seq: 2,
            ..Entry::new(Kind::Tool, Outcome::Ok, "c1", "read_document")
        },
    ];
    assert!(lines(&entries, &chats()).is_empty());
}

#[test]
fn a_connection_is_named_and_a_page_by_its_site() {
    let tool = |seq, name: &str, arguments: &str| Entry {
        seq,
        arguments: arguments.into(),
        run: Some("r1".into()),
        ..Entry::new(Kind::Tool, Outcome::Ok, "c1", name)
    };
    let entries = [
        tool(1, "browser__fetch", r#"{"url":"https://example.org/a?b"}"#),
        tool(2, "tracker__create_issue", "{}"),
    ];
    let line = lines(&entries, &chats()).remove(0);
    assert_eq!(line.pages, ["example.org"]);
    assert_eq!(line.connections, ["tracker"]);
}

#[test]
fn a_service_used_in_a_row_is_one_line() {
    let speech = |seq| Entry {
        seq,
        arguments: "voice.example.test".into(),
        ..Entry::new(Kind::Egress, Outcome::Approved, "", "speech_synthesis")
    };
    let all = lines(&[speech(1), speech(2)], &chats());
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].kind, ActivityKind::Service);
    assert_eq!(all[0].about.as_deref(), Some("speech_synthesis"));
}

#[test]
fn a_search_no_tool_call_made_names_its_service() {
    let line = lines(&[service_entry(1, "", "Bing", None)], &chats()).remove(0);
    assert_eq!(line.kind, ActivityKind::Service);
    assert_eq!(line.pages, ["Bing"]);
}

#[test]
fn a_service_asked_twice_for_one_search_is_named_once() {
    let entries = [
        service_entry(1, "c1", "Wikipedia", Some("r1")),
        service_entry(2, "c1", "Wikipedia", Some("r1")),
        search_entry(3, "c1", true),
    ];
    let line = lines(&entries, &chats()).remove(0);
    assert_eq!(line.searches[0].services, ["Wikipedia"]);
}
