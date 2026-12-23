//! Turn policy, prompts, message history and titles.

use super::*;

#[test]
fn changes_outside_the_connectors_follow_the_approval_mode() {
    use ApprovalMode::*;
    assert_eq!(change_gate(Ask, false), ChangeGate::Ask);
    assert_eq!(change_gate(AcceptEdits, false), ChangeGate::Ask);
    // Approved just now under an agent's policy, or "Always allow" earlier in the chat.
    assert_eq!(change_gate(Ask, true), ChangeGate::Run);
    assert_eq!(change_gate(Auto, false), ChangeGate::Run);
    assert_eq!(change_gate(Autonomous, false), ChangeGate::Run);
    // An approval never lets a change through where changes are refused.
    assert_eq!(change_gate(Plan, true), ChangeGate::RefuseInPlan);
    assert_eq!(change_gate(Unattended, true), ChangeGate::RefuseUnattended);
}

#[test]
fn the_prompt_uses_the_users_local_time() {
    use chrono::TimeZone as _;
    let lisbon_summer = chrono::FixedOffset::east_opt(3600)
        .unwrap()
        .with_ymd_and_hms(2026, 7, 1, 0, 30, 0)
        .unwrap();
    let line = local_time_line(lisbon_summer);
    // 00:30 at UTC+1 is July 1 for the user but still June 30 in UTC.
    assert!(
        line.starts_with("Today is Wednesday, July 1, 2026 in the user's time zone ("),
        "{line}"
    );
    assert!(line.contains("UTC+01:00"), "{line}");
}

#[test]
fn preamble_carries_instructions_and_project() {
    let instructions = Instructions {
        tone: "concise".into(),
        custom: "Use metric units.".into(),
        name: "Ana".into(),
    };
    let project = Project {
        id: "p".into(),
        name: "Garden".into(),
        instructions: "Plants only.".into(),
        tone: String::new(),
        icon: String::new(),
        library_id: None,
        repo_ids: vec![],
        agent_ids: vec![],
        share_mode: store::ShareMode::Off,
        sources: Vec::new(),
    };
    let text = preamble(
        &Context {
            instructions: Some(&instructions),
            project: Some(&project),
            workdir: Some("/src/app"),
            ..Default::default()
        },
        &[],
    );
    assert!(text.contains("Ana"));
    assert!(text.contains("Be brief"));
    assert!(text.contains("Use metric units."));
    assert!(text.contains("\"Garden\""));
    assert!(text.contains("Plants only."));
    assert!(text.contains("`/src/app`"));
    assert!(!text.contains("tools on the user's computer"));
}

#[test]
fn regenerating_drops_the_last_reply() {
    let mut c = Conversation::new("c".into(), None, None);
    c.messages.push(Message::user("one"));
    c.messages.push(Message::assistant("first"));
    c.messages.push(Message::user("two"));
    c.messages.push(Message::assistant("second"));
    c.ratings.push((3, 1));
    assert!(rewind_to_last_prompt(&mut c));
    assert_eq!(c.messages.len(), 3);
    assert!(c.ratings.is_empty());
}

#[test]
fn images_ride_with_the_message() {
    let png = ImageInput {
        media_type: "image/png".into(),
        data: "iVBORw0KGgo=".into(),
    };
    let m = user_message("look", std::slice::from_ref(&png)).unwrap();
    let Message::User { content } = m else {
        panic!()
    };
    assert_eq!(content.len(), 2);
    assert!(user_message(
        "x",
        &[ImageInput {
            media_type: "image/tiff".into(),
            data: "AA==".into()
        }]
    )
    .is_err());
    assert!(user_message("x", &vec![png; 7]).is_err());
    assert_eq!(user_message("plain", &[]).unwrap(), Message::user("plain"));
}

#[test]
fn image_padding_decides_the_eight_mib_boundary_before_send() {
    let dir = tempfile::tempdir().unwrap();
    let state = ChatState::default();
    let mut request = turn_tests::request("look", ApprovalMode::Ask);
    // The same encoded length represents 8 MiB - 1, exactly 8 MiB and 8 MiB + 1.
    let data = "AAAA".repeat(8 * 1024 * 1024 / 3 + 1);
    let tail = data.len() - 4;
    request.images.push(ImageInput {
        media_type: "image/png".into(),
        data,
    });
    for ending in ["AA==", "AAA="] {
        request.images[0].data.replace_range(tail.., ending);
        let _cancel = begin_send(&state, dir.path(), &request).unwrap();
        state.finish(&request.conversation_id);
        assert!(user_message("look", &request.images).is_ok());
    }
    request.images[0].data.replace_range(tail.., "AAAA");
    assert!(begin_send(&state, dir.path(), &request).is_err());
    assert!(!state.is_running(&request.conversation_id));
    assert!(user_message("look", &request.images).is_err());
}

#[test]
fn chat_images_require_canonical_standard_base64() {
    for data in [
        "",
        "A",
        "AA",
        "AAA",
        "AAAAA",
        "AAAAAA",
        "AAAAAAA",
        "=AAA",
        "A===",
        "AA=A",
        "AA==AAAA",
        "AAA=AAAA",
        "AB==",
        "AAB=",
        "AAAAAB==",
        "AAAAAAB=",
        "AA-_",
        "-_AAAAAA",
        "AA\nA",
        "AA AAAAA",
        "éAAAAAA",
        "data:image/png;base64,AA==",
    ] {
        let image = ImageInput {
            media_type: "image/png".into(),
            data: data.into(),
        };
        assert!(user_message("look", &[image]).is_err(), "accepted {data:?}");
    }
}

#[test]
fn chat_checks_all_six_images_before_reserving_the_turn() {
    let dir = tempfile::tempdir().unwrap();
    let state = ChatState::default();
    let mut request = turn_tests::request("look", ApprovalMode::Ask);
    let png = ImageInput {
        media_type: "image/png".into(),
        data: "+/AA+/8=".into(),
    };
    request.images = vec![png.clone(); 6];
    let Message::User { content } = user_message("look", &request.images).unwrap() else {
        panic!()
    };
    assert_eq!(content.len(), 7);
    let _cancel = begin_send(&state, dir.path(), &request).unwrap();
    request.images[5].data = "AB==".into();
    // Even with a busy chat the image error wins, without disturbing that turn.
    let error = begin_send(&state, dir.path(), &request).unwrap_err();
    assert_eq!(
        error.to_string(),
        user_message("look", &request.images)
            .unwrap_err()
            .to_string()
    );
    assert!(state.is_running(&request.conversation_id));
    state.finish(&request.conversation_id);
    assert!(begin_send(&state, dir.path(), &request).is_err());
    request.images[5] = ImageInput {
        media_type: "image/tiff".into(),
        data: "AA==".into(),
    };
    assert!(begin_send(&state, dir.path(), &request).is_err());
    request.images[5] = png.clone();
    request.images.push(png);
    assert!(begin_send(&state, dir.path(), &request).is_err());
    assert!(!state.is_running(&request.conversation_id));
}

#[test]
fn an_image_alone_asks_the_default_question_without_rewinding() {
    let mut chat = Conversation::new("chat-1".into(), None, None);
    let mut request = turn_tests::request("", ApprovalMode::Ask);
    request.images.push(ImageInput {
        media_type: "image/png".into(),
        data: "iVBORw0KGgo=".into(),
    });
    let expected = user_message("What is in this image?", &request.images).unwrap();
    apply_request(&mut chat, &request, "").unwrap();
    assert_eq!(chat.messages[0], expected);
    chat.messages.push(Message::assistant("First answer"));
    request.text = " \n".into();
    apply_request(&mut chat, &request, request.text.trim()).unwrap();
    assert_eq!(chat.messages[1], Message::assistant("First answer"));
    assert_eq!(chat.messages[2], expected);
    assert!(chat.branches.is_empty());
    // Empty text without an attachment still regenerates the most recent answer.
    chat.messages.push(Message::assistant("Second answer"));
    request.images.clear();
    apply_request(&mut chat, &request, "").unwrap();
    assert_eq!(chat.messages.len(), 3);
    assert_eq!(chat.messages[2], expected);
}

#[test]
fn streamed_placeholders_are_restored_across_chunks() {
    let mut r = privacy::Redactions::default();
    r.redact("mail ana@x.pt");
    let mut held = String::new();
    let mut out = String::new();
    for chunk in ["Writing to [EM", "AIL_1", "] now, [see] notes"] {
        out.push_str(&restore_streamed(&r, &mut held, chunk));
    }
    out.push_str(&r.restore(&held));
    assert_eq!(out, "Writing to ana@x.pt now, [see] notes");
}

#[test]
fn titles_ignore_composer_directives() {
    assert_eq!(
        strip_directives(
            "Use a canvas for this.\n\nUse the \"deep-research\" skill.\n\nAI in 2026?"
        ),
        "AI in 2026?"
    );
    assert_eq!(
        strip_directives("> quoted line\n> more\n\nWhat does it mean?"),
        "What does it mean?"
    );
    assert_eq!(strip_directives("Plain question"), "Plain question");
    assert_eq!(strip_directives("Create 2 images (variations) with generate_image (shape: square, count: 2). This is a mascot.\n\nmascot for ERSE"), "mascot for ERSE");
}

#[test]
fn background_provider_404_names_the_provider_and_recovery() {
    let raw = "ProviderResponseError: status 404 Not Found:";
    let often = "The connection broke off 3 times, so the reply was not started again.";
    // Among the service's own words, which the card shows under Details.
    assert_eq!(
        with_breaks(
            format!(
                "{} (HTTP 529: Overloaded.)",
                cortex_kernel::provider_error::TROUBLE
            ),
            Some(3),
            str::to_owned
        ),
        format!(
            "{} (HTTP 529: Overloaded. {often})",
            cortex_kernel::provider_error::TROUBLE
        )
    );
    assert_eq!(
        with_breaks("Stream ended (early)".into(), Some(3), str::to_owned),
        format!("Stream ended (early). {often}")
    );
    assert_eq!(
        with_breaks("Stream ended".into(), None, str::to_owned),
        "Stream ended"
    );
    let message = turn_error(raw, "openai/example", None, str::to_owned);
    assert!(message.contains("OpenAI") && message.contains("Settings → Model"));
    assert!(!message.contains("404"));
    assert_eq!(
        turn_error(raw, "custom/example", None, |_| "Verifica {0}".into()),
        "Verifica custom"
    );
    assert_eq!(
        turn_error("File missing", "openai/example", None, str::to_owned),
        "File missing"
    );
}

#[test]
fn titles_fall_back_to_the_first_line() {
    let mut c = Conversation::new("c".into(), None, None);
    assert_eq!(fallback_title(&c), "New chat");
    c.messages
        .push(Message::user("Plan a trip to Lisbon\nwith kids"));
    assert_eq!(fallback_title(&c), "Plan a trip to Lisbon");
    c.messages[0] = Message::user("x".repeat(100));
    assert_eq!(fallback_title(&c).chars().count(), 48);
}

/// Report 04 Q11: titles in the interface language, the message's when it is unknown.
#[test]
fn titles_are_asked_in_the_interface_language() {
    assert_eq!(title_language("pt"), Some("European Portuguese"));
    assert_eq!(title_language("pt-PT"), Some("European Portuguese"));
    assert_eq!(title_language("EN"), Some("English"));
    assert_eq!(title_language("ar"), Some("Arabic"));
    assert_eq!(title_language("xx"), None);
    assert_eq!(title_language(""), None);
    // Every language the interface offers has a name.
    for (code, _) in crate::chat::ui_language::LANGUAGES {
        assert!(title_language(code).is_some(), "{code}");
    }
    let pt = title_prompt("How do I boil an egg?", "", Some("pt"));
    assert!(pt.contains("in European Portuguese."), "{pt}");
    assert!(!pt.contains("message's language"));
    // "Make an app to split a bill" is not a chat about the language the answer picked.
    assert!(
        pt.contains("technology that the message does not name"),
        "{pt}"
    );
    for none in [None, Some("xx")] {
        let p = title_prompt("How do I boil an egg?", "", none);
        assert!(p.contains("in the message's language."), "{p}");
    }
}

#[test]
fn events_serialize_for_the_page() {
    let submitted = ChatEvent::Submitted {
        conversation_id: "c".into(),
        from: 3,
    };
    assert_eq!(
        serde_json::to_value(submitted).unwrap(),
        serde_json::json!({"type": "submitted", "conversationId": "c", "from": 3})
    );
    let event = ChatEvent::ToolEnd {
        widget: None,
        conversation_id: "c".into(),
        call_id: "1".into(),
        output: "ok".into(),
        is_error: false,
    };
    assert_eq!(
        serde_json::to_value(event).unwrap(),
        serde_json::json!({"type": "toolEnd", "conversationId": "c", "callId": "1", "output": "ok", "isError": false})
    );
}
