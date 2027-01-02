//! What a card's message says on the phone, and when a button there counts.

use super::*;

/// What a yes covers beyond this call is in the message that has the button.
#[tokio::test]
async fn a_yes_from_the_phone_says_why_it_asks_and_what_else_it_covers() {
    let tool = cortex_kernel::tool::ChatTool {
        name: "bash__run".into(),
        description: String::new(),
        parameters: serde_json::Value::Null,
        connector_id: Some("bash".into()),
        tool_name: "run".into(),
        read_only: false,
    };
    let why = crate::chat::approval::Why {
        reasons: vec!["it sends something to other people or services"],
        task: true,
        ..Default::default()
    };
    let input = json!({ "command": "make secret-name" });
    let card = Card::of(None, "r1", &tool, &input, &why, None);
    let text = message(&card, false, true, &english);
    assert!(
        text.contains("It asks because it sends something"),
        "{text}"
    );
    assert!(
        text.contains("lets the next isolated commands run"),
        "{text}"
    );
    assert!(!text.contains("secret-name"), "{text}");
    let closed = message(&card, true, false, &english);
    assert!(!closed.contains("asks because") && !closed.contains("isolated"));
}

/// A yes covers what the app's card shows. Where the message cannot show it, it has no button,
/// also with irreversible actions allowed.
#[tokio::test]
async fn a_yes_to_something_the_message_cannot_show_is_given_in_the_app() {
    let tool = cortex_kernel::tool::ChatTool {
        name: "bash__run".into(),
        description: String::new(),
        parameters: serde_json::Value::Null,
        connector_id: Some("bash".into()),
        tool_name: "run".into(),
        read_only: false,
    };
    let hidden = crate::chat::approval::Why {
        untrusted: Some(cortex_tools::exposure::ApprovalReason {
            kind: "hidden_text",
            sources: Vec::new(),
            destination: None,
        }),
        ..Default::default()
    };
    for (what, why, has_buttons) in [
        ("nothing more", Default::default(), true),
        ("hidden text", hidden, false),
    ] {
        let bot = FakeBot::start().await;
        let (remote, approvals) = (Remote::default(), PendingApprovals::default());
        remote.set_courier(Some(Arc::new(Quiet)));
        let (id, _rx) = approvals.register(Some("c1"));
        let card = Card::of(None, &id, &tool, &json!({ "command": "ls" }), &why, None);
        remote.offer(Some("c1"), || card.clone());
        let mut s = settings(&[7]);
        s.approve_irreversible = true;
        let sent = Sent::default();
        deliver(&bot.api(), &remote, &sent, &s, &card, false, &english).await;
        let message = bot.calls("sendMessage").remove(0);
        assert_eq!(message.get("reply_markup").is_some(), has_buttons, "{what}");
        let text = message["text"].as_str().unwrap();
        assert_eq!(
            text.contains("cannot show all of it"),
            !has_buttons,
            "{what}: {text}"
        );
    }
}

fn call(connector: &str, name: &str) -> cortex_kernel::tool::ChatTool {
    cortex_kernel::tool::ChatTool {
        name: format!("{connector}__{name}"),
        description: String::new(),
        parameters: Value::Null,
        connector_id: Some(connector.into()),
        tool_name: name.into(),
        read_only: false,
    }
}

/// What the phone gets of a card, with irreversible actions allowed there: its text, and whether
/// it has buttons. `from_there`: a message from the phone started the turn.
async fn on_the_phone(
    tool: &cortex_kernel::tool::ChatTool,
    why: &crate::chat::approval::Why,
    from_there: bool,
) -> (String, bool) {
    let input = json!({ "to": "ana@example.com" });
    let bot = FakeBot::start().await;
    let (remote, approvals) = (Remote::default(), PendingApprovals::default());
    remote.set_courier(Some(Arc::new(Quiet)));
    let (id, _rx) = approvals.register(Some("c1"));
    let runs = crate::chat::scheduled_runs::ScheduledRuns::default();
    if from_there {
        let message = crate::chat::scheduled_runs::Message {
            ask_in: Some("7".into()),
            ..Default::default()
        };
        runs.begin_message("c1", message);
    }
    let card = Card::of(None, &id, tool, &input, why, None);
    let card = card.asked_in(&runs, Some("c1"), &input, why);
    remote.offer(Some("c1"), || card.clone());
    let mut s = settings(&[7]);
    s.approve_irreversible = true;
    let sent = Sent::default();
    deliver(&bot.api(), &remote, &sent, &s, &card, false, &english).await;
    let message = bot.calls("sendMessage").remove(0);
    let text = message["text"].as_str().unwrap().to_string();
    (text, message.get("reply_markup").is_some())
}

fn read(
    kind: &'static str,
    sources: &[&'static str],
) -> Option<cortex_tools::exposure::ApprovalReason> {
    Some(cortex_tools::exposure::ApprovalReason {
        kind,
        sources: sources.to_vec(),
        destination: None,
    })
}

/// A card that the app made does not say what the step would send or do. So the phone answers only
/// what stays inside and can be put back, whatever the person allowed there.
#[tokio::test]
async fn a_step_whose_effect_is_not_in_the_message_is_answered_in_the_app() {
    use crate::chat::approval::Why;
    use cortex_kernel::approval::decide::{Outward, Reason};
    use cortex_kernel::approval::OUTSIDE_SANDBOX;
    let because = |reason: Reason| Why {
        reasons: reason.why().into_iter().collect(),
        lasting: reason.lasting(),
        ..Why::default()
    };
    let here = Why {
        reasons: vec![OUTSIDE_SANDBOX],
        ..Why::default()
    };
    let (mail, shell) = (call("email", "send_email"), call("bash", "run"));
    let (site, tracker) = (
        call("browser", "browser_act"),
        call("mcp-x", "create_issue"),
    );
    for (what, tool, why, in_app) in [
        (
            "sends",
            &mail,
            because(Reason::Outside(Outward::Send)),
            true,
        ),
        (
            "deletes",
            &call("files", "tidy"),
            because(Reason::Deletes),
            true,
        ),
        ("runs on the computer", &shell, here, true),
        ("acts on a website", &site, because(Reason::Website), true),
        (
            "may use the network",
            &shell,
            because(Reason::Network),
            true,
        ),
        ("nobody knows", &tracker, because(Reason::Unknown), true),
        (
            "a site for the machine",
            &call("machine", "allow_domain"),
            Why::default(),
            true,
        ),
        (
            "asked by its mode",
            &call("files", "write_file"),
            Why::default(),
            false,
        ),
    ] {
        let (text, buttons) = on_the_phone(tool, &why, false).await;
        assert_eq!(buttons, !in_app, "{what}: {text}");
        assert_eq!(
            text.to_lowercase().contains("open the app"),
            in_app,
            "{what}: {text}"
        );
        assert!(!text.contains("ana@example.com"), "{what}: {text}");
        if tool.tool_name != "allow_domain" {
            // Asked from the phone, the step is there whole.
            let (text, buttons) = on_the_phone(tool, &why, true).await;
            assert!(
                buttons && text.contains("ana@example.com"),
                "{what}: {text}"
            );
        }
    }
}

/// The same sentences as the app's card (`approval-reasons.ts`), wherever the button is.
#[tokio::test]
async fn the_phone_says_what_the_chat_had_read() {
    use crate::chat::approval::Why;
    let web = "This chat has read web pages, which other people write.";
    let mail = "This chat has read mail, which other people write.";
    let service = "This chat has read content from a connected service";
    let several = "This chat has read content from outside, such as";
    let own = "This chat has read what its commands printed";
    let connector = "This chat can use a connection that you added by hand";
    let tool = call("files", "write_file");
    for (kind, sources, gate, says) in [
        ("untrusted_content", &["web", "shell"][..], false, Some(web)),
        ("untrusted_write", &["mail"][..], true, Some(mail)),
        ("untrusted_content", &["service"][..], false, Some(service)),
        (
            "untrusted_content",
            &["mail", "web"][..],
            false,
            Some(several),
        ),
        ("untrusted_write", &["shell"][..], true, Some(own)),
        (
            "untrusted_write",
            &["shell", "connector"][..],
            true,
            Some(connector),
        ),
        // As in the app, not where something else is the reason.
        ("untrusted_content", &["shell"][..], false, None),
    ] {
        let why = Why {
            untrusted: read(kind, sources),
            gate,
            reasons: match gate {
                true => Vec::new(),
                false => vec!["this agent asks first before using it"],
            },
            ..Why::default()
        };
        for from_there in [true, false] {
            let (text, _) = on_the_phone(&tool, &why, from_there).await;
            for line in [web, mail, service, several, own, connector] {
                assert_eq!(
                    text.contains(line),
                    says == Some(line),
                    "{sources:?}: {text}"
                );
            }
        }
    }
}

#[tokio::test]
async fn the_phone_says_when_a_step_may_go_beyond_the_request() {
    use cortex_kernel::approval::RiskLevel;
    let why = crate::chat::approval::Why {
        decisor: Some(RiskLevel::Beyond),
        ..Default::default()
    };
    let tool = call("files", "write_file");
    for from_there in [true, false] {
        let (text, buttons) = on_the_phone(&tool, &why, from_there).await;
        assert!(text.contains(RiskLevel::Beyond.sentence()), "{text}");
        assert_eq!(buttons, from_there, "{text}");
    }
}

/// A yes from the phone counts for the next steps as one in the app does, so it says so.
#[tokio::test]
async fn the_phone_says_that_the_next_steps_will_not_ask() {
    use crate::chat::approval::Why;
    use cortex_kernel::approval::decide::Reason;
    let tool = call("browser", "browser_act");
    for (reason, lasts) in [
        (
            Reason::ReadElsewhere,
            "the next ones here run without asking until the chat reads from somewhere else again",
        ),
        (
            Reason::ReadThenActs,
            "the next ones run without asking until it reads something from outside again",
        ),
    ] {
        for once_only in [false, true] {
            let why = Why {
                reasons: reason.why().into_iter().collect(),
                lasting: reason.lasting(),
                once_only,
                ..Why::default()
            };
            let (text, buttons) = on_the_phone(&tool, &why, true).await;
            assert!(buttons, "{text}");
            assert_eq!(text.contains(lasts), !once_only, "{text}");
            let (text, buttons) = on_the_phone(&tool, &why, false).await;
            assert!(!buttons, "{text}");
        }
    }
}

/// As in the app: what cannot be seen comes before anything else that was read.
#[tokio::test]
async fn the_phone_says_that_something_cannot_be_seen() {
    let tool = call("email", "send_email");
    for gate in [true, false] {
        let why = crate::chat::approval::Why {
            untrusted: read("hidden_text", &["web"]),
            gate,
            ..Default::default()
        };
        let (text, buttons) = on_the_phone(&tool, &why, true).await;
        assert!(!buttons);
        let hidden = "What this step sends has characters that cannot be seen.";
        assert!(text.contains(hidden), "{text}");
        assert!(!text.contains("This chat has read"), "{text}");
    }
}

/// A command that asks each time says nothing of the next ones.
#[tokio::test]
async fn a_yes_to_one_command_promises_nothing_of_the_next() {
    use cortex_kernel::approval::decide::Reason;
    use cortex_kernel::approval::OUTSIDE_SANDBOX;
    for once_only in [false, true] {
        let why = crate::chat::approval::Why {
            reasons: vec![Reason::ReadOutside.why().unwrap(), OUTSIDE_SANDBOX],
            once_only,
            ..Default::default()
        };
        let (text, _) = on_the_phone(&call("bash", "run"), &why, true).await;
        let promise = "the next ones run without asking";
        assert_eq!(text.contains(promise), !once_only, "{text}");
        let here = "It runs on your computer, with access to your files";
        assert_eq!(text.contains(here), once_only, "{text}");
    }
}

/// The title can be the first message, with a value that only the vault knows to be a secret.
#[tokio::test]
async fn a_secret_of_the_vault_is_not_in_the_title() {
    let dir = tempfile::tempdir().unwrap();
    let mut chat = crate::chat::store::Conversation::new("c1".into(), None, None);
    chat.title = "Sign in with azulejo-42".into();
    crate::chat::store::save_conversation(dir.path(), &chat).unwrap();
    let secrets = vec![("SHOP".to_string(), "azulejo-42".to_string())];
    let card = async {
        let (tool, input) = (call("files", "write_file"), json!({}));
        let why = Default::default();
        Card::of(Some(dir.path()), "r1", &tool, &input, &why, Some("c1"))
    };
    let card = crate::chat::vault::scope(secrets, card).await;
    let text = message(&card, false, true, &english);
    assert!(text.contains("Sign in with"), "{text}");
    assert!(!text.contains("azulejo-42"), "{text}");
}

/// Once answered there is nothing left to open the app for.
#[tokio::test]
async fn a_settled_message_asks_for_nothing_more() {
    for (privado, more_in_app, irreversible) in [
        (false, false, true),
        (false, true, false),
        (true, false, false),
    ] {
        let bot = FakeBot::start().await;
        let (remote, approvals) = (Remote::default(), PendingApprovals::default());
        let (mut card, _rx) = waiting(&remote, &approvals, irreversible);
        card.more_in_app = more_in_app;
        let (s, sent) = (settings(&[7]), Sent::default());
        deliver(&bot.api(), &remote, &sent, &s, &card, privado, &english).await;
        let first = bot.calls("sendMessage").remove(0);
        let asks = |body: &Value| {
            body["text"]
                .to_string()
                .to_lowercase()
                .contains("open the app")
        };
        assert!(asks(&first), "{first}");
        let messages = sent.settle(&card.request_id, Settled::ApprovedInApp);
        edit(&bot.api(), &messages, Settled::ApprovedInApp, &english).await;
        let last = bot.calls("editMessageText").remove(0);
        assert!(!asks(&last), "{last}");
        let text = last["text"].as_str().unwrap();
        assert!(
            text.contains("Researcher") && text.ends_with("Approved in the app."),
            "{text}"
        );
    }
}

/// The person turned something off after the message was sent: its button does nothing any more.
#[tokio::test]
async fn a_button_counts_only_while_the_settings_allow_it() {
    let on = Settings {
        approve_irreversible: true,
        ..settings(&[7])
    };
    let mut no_approvals = on.clone();
    no_approvals.approvals = false;
    for (what, now, privado) in [
        ("irreversible actions", settings(&[7]), false),
        ("approvals", no_approvals, false),
        ("Privado", on.clone(), true),
    ] {
        let bot = FakeBot::start().await;
        let (remote, approvals) = (Remote::default(), PendingApprovals::default());
        remote.set_courier(Some(Arc::new(Quiet)));
        let (id, mut rx) = approvals.register(Some("c1"));
        let card = asked(&id, &json!({ "to": "ana@example.com" }));
        remote.offer(Some("c1"), || card.clone());
        let sent = Sent::default();
        deliver(&bot.api(), &remote, &sent, &on, &card, false, &english).await;
        let (approve, _) = buttons(&bot.calls("sendMessage")[0]);
        let pressed = press_by(7, 7, &approve);
        let reply = press(&remote, &approvals, &now, privado, &pressed);
        assert_eq!(reply, Reply::InApp, "{what}");
        assert!(rx.try_recv().is_err(), "{what}");
        let reply = press(&remote, &approvals, &on, false, &pressed);
        assert_eq!(reply, Reply::Decided { approve: true }, "{what}");
    }
}

/// What a yes would have allowed is of no use once somebody answered or nobody did.
#[tokio::test]
async fn a_settled_message_says_what_was_asked_and_how_it_ended() {
    for settled in [
        Settled::RefusedInApp,
        Settled::Expired,
        Settled::ApprovedThere,
    ] {
        let bot = FakeBot::start().await;
        let (remote, approvals) = (Remote::default(), PendingApprovals::default());
        let (card, _rx) = waiting(&remote, &approvals, false);
        let card = Card {
            isolated: true,
            reasons: vec!["it sends something to other people or services"],
            notes: vec!["If you allow it, the next ones run without asking."],
            pushes: None,
            ..card
        };
        let (s, sent) = (settings(&[7]), Sent::default());
        deliver(&bot.api(), &remote, &sent, &s, &card, false, &english).await;
        let messages = sent.settle(&card.request_id, settled);
        edit(&bot.api(), &messages, settled, &english).await;
        let last = bot.calls("editMessageText").remove(0);
        let text = last["text"].as_str().unwrap();
        for gone in ["needs your approval", "asks because", "without asking"] {
            assert!(!text.contains(gone), "{gone}: {text}");
        }
        for kept in ["Researcher", "write_file (files)", "Tidy the notes"] {
            assert!(text.contains(kept), "{kept}: {text}");
        }
        assert!(text.ends_with(&settled_line(settled, &english)), "{text}");
    }
}

/// The phone names the addresses as the card does, or says that Cortex cannot tell. More than the
/// message has room for is for the app.
#[tokio::test]
async fn the_phone_says_where_a_push_goes() {
    let unclear = "Cortex cannot tell where this command sends the work. Check the command.";
    let long = format!("https://h.invalid/{}", "a".repeat(1000));
    for (to, says) in [
        (None, vec![]),
        (Some(vec![]), vec![unclear]),
        (
            Some(vec!["https://h.invalid/x.git", "\thttps://f.invalid/x"]),
            vec![
                "This push goes to: https://h.invalid/x.git",
                "Large files go to: https://f.invalid/x",
            ],
        ),
        (Some(vec![long.as_str()]), vec![]),
        // Each has room, and all of them do not.
        (Some(vec![&long[..250]; 5]), vec![]),
    ] {
        let too_long = to.as_ref().is_some_and(|to| to.concat().len() > 1000);
        let why = crate::chat::approval::Why {
            pushes: to.map(|to| to.into_iter().map(str::to_string).collect()),
            ..Default::default()
        };
        let (text, buttons) = on_the_phone(&call("mail", "send_email"), &why, true).await;
        for line in [
            "This push goes to",
            "Large files go to",
            "Cortex cannot tell",
        ] {
            let said = says.iter().any(|one| one.starts_with(line));
            assert_eq!(text.contains(line), said, "{line} in {text}");
        }
        assert!(says.iter().all(|line| text.contains(line)), "{text}");
        assert_eq!(buttons, !too_long, "{text}");
    }
}
