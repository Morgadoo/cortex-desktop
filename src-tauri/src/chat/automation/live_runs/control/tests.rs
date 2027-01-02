//! Commands cross the same file boundary as the window, including torn and repeated lines.
use super::*;
use crate::chat::live_runs::{read_events, terminal_recorder, Kind, EVENTS_FILE};

#[test]
fn answers_use_the_windows_request_id_and_default_to_once() {
    for (kind, yes) in [("approve", true), ("deny", false)] {
        let command: Command =
            serde_json::from_value(json!({"kind":kind,"requestId":"card"})).unwrap();
        let encoded = serde_json::to_value(&command).unwrap();
        assert_eq!(encoded["requestId"], "card");
        assert_eq!(
            matches!(command, Command::Approve { always: false, .. }),
            yes
        );
    }
    assert!(
        serde_json::from_value::<Command>(json!({"kind":"approve","request_id":"card"})).is_err()
    );
}

#[tokio::test]
async fn controls_apply_once_and_only_chat_queues() {
    let dir = tempfile::tempdir().unwrap();
    let rec = terminal_recorder(dir.path(), Kind::Chat, String::new(), "test", "chat").unwrap();
    rec.listen();
    let path = rec.dir().join(FILE);
    let state = ChatState::default();
    let cancel = state.begin("chat").unwrap();
    let mut queue = VecDeque::new();
    let mut reader = Reader::default();
    let queued = || Command::Queue {
        text: "/save example".into(),
    };
    assert!(!apply(queued(), &state, "chat", None, None));
    append(&path, queued()).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    std::fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
    reader.poll(&rec, |_| panic!("incomplete"));
    std::fs::write(&path, [bytes.clone(), bytes].concat()).unwrap();
    append(
        &path,
        Command::Steer {
            text: "shorter".into(),
        },
    )
    .unwrap();
    append(&path, Command::Stop).unwrap();
    reader.poll(&rec, |cmd| {
        apply(cmd, &state, "chat", Some(&mut queue), None)
    });
    reader.poll(&rec, |_| panic!("replay"));
    assert_eq!(queue, ["/save example"]);
    assert_eq!(state.take_steering("chat"), [("shorter".into(), false)]);
    assert!(*cancel.borrow());
    let (events, _) = read_events(&rec.dir().join(EVENTS_FILE), 0);
    assert_eq!(events[2].event["type"], "control_refused");
    assert_eq!(events[4].event["type"], "control_applied");
    assert!(Writer::default()
        .send(dir.path(), "../chat", Command::Stop)
        .is_err());
}
