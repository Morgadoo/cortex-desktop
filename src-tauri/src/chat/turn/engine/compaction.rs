//! Summarising earlier turns when a conversation nears its model's window.

use super::*;

/// Summarizes the turns before the last few once the conversation nears the model's window.
/// What [`compact_if_needed`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Compaction {
    /// The context fits, or there is nothing older than the recent turns to summarize.
    NotNeeded,
    Done,
    Failed,
    /// A fold inside the turn failed: it may be tried again later in the turn.
    FoldFailed,
}

/// Whether the instructions and tools leave the chat any room under the share of the window at
/// which it is summarised. On a server started with less (Ollama's default can be 4,096 tokens)
/// a summary before every message would cost a request each time and gain nothing.
pub(super) fn leaves_room(
    window: u64,
    system: &str,
    tools: Vec<rig_core::completion::ToolDefinition>,
) -> bool {
    let opening = CompletionRequest::new(Message::user(""))
        .preamble(system.to_string())
        .tools(tools);
    !context::should_compact(context::request_tokens(&opening), window)
}

/// Where the chat would be summarised before the next request, with the model's own notes when
/// it is a fold inside the turn. Earlier turns go first; with none to summarize, the steps of
/// the running turn are folded, when the model asked for it or the context is nearly full (see
/// `fold`).
pub(super) fn due(
    conversation: &Conversation,
    window: u64,
    request: &TurnRequest,
    fold_failures: u8,
) -> Option<(usize, Option<String>)> {
    let measured = if conversation.usage.context_tokens > 0 {
        conversation.usage.context_tokens
    } else {
        context::estimate_tokens(&context::request_messages(
            &conversation.messages,
            conversation.summary.as_ref(),
            conversation.cleared_upto,
        ))
    };
    let covered = conversation.summary.as_ref().map_or(0, |s| s.upto);
    let between = context::should_compact(measured, window)
        .then(|| context::compaction_point(&conversation.messages, covered))
        .flatten();
    match between {
        Some(point) => Some((point, None)),
        None => super::fold::due(conversation, measured, window, request, fold_failures)
            .map(|(point, notes)| (point, Some(notes))),
    }
}

/// The tokens past which [`due`] summarises this chat by itself once the person writes again, for
/// the context view. `None` while there is nothing older to summarise.
pub(in crate::chat) fn summarizes_past(chat: &Conversation, window: u64) -> Option<u64> {
    let covered = chat.summary.as_ref().map_or(0, |s| s.upto);
    let next = [chat.messages.as_slice(), &[Message::user("")]].concat();
    let between = context::compaction_point(&next, covered)
        .map(|_| (window as f64 * context::COMPACT_AT) as u64);
    let fold = super::fold::by_itself_past(&next, covered, window);
    between.into_iter().chain(fold).min()
}

pub(super) async fn compact_if_needed(
    host: &dyn Host,
    (model, reference, (run, step)): (&DynModel<Completion>, &str, (&str, usize)),
    conversation: &mut Conversation,
    window: u64,
    config_dir: &std::path::Path,
    request: &TurnRequest,
    fold_failures: u8,
) -> Compaction {
    let Some((point, notes)) = due(conversation, window, request, fold_failures) else {
        return Compaction::NotNeeded;
    };
    let covered = conversation.summary.as_ref().map_or(0, |s| s.upto);
    let id = conversation.id.clone();
    host.emit(ChatEvent::Compacting {
        conversation_id: id.clone(),
    });
    let mut older = conversation.messages[covered..point].to_vec();
    stopped::close(&mut older, host.registry());
    let transcript = context::transcript(&older);
    let previous = conversation.summary.as_ref().map(|s| s.text.as_str());
    let (prompt, most, wait) = match &notes {
        // A thinking model spends part of this on its thinking before it writes the note.
        Some(notes) => (
            context::fold_prompt(previous, notes, &transcript),
            32_000u64,
            300,
        ),
        None => (context::summary_prompt(previous, &transcript), 1500u64, 120),
    };
    let call = CompletionRequest::new(Message::user(prompt)).max_tokens(most);
    let mut call = crate::chat::connect::as_errand(reference, call);
    let redactions = privacy::filter(config_dir, reference, &mut call, false);
    crate::chat::connect::record_egress(
        config_dir,
        "compaction",
        &id,
        None,
        reference,
        &call,
        Vec::new(),
    );
    // A fold's note comes after minutes of thinking: it is streamed, since a connection that
    // stays silent that long is dropped on the way (seen: every fold over 40 s was lost).
    let folding = notes.is_some();
    let mut attempt = steps::Attempt::begin(config_dir, (run, step), reference, None);
    let mut reply = tokio::time::timeout(std::time::Duration::from_secs(wait), async {
        if !folding {
            return model.call(call).await;
        }
        let mut stream = model.stream(call)?;
        while let Some(item) = stream.next().await {
            if item.is_ok() {
                attempt.piece(tokio::time::Instant::now());
            }
        }
        stream.finish().await
    })
    .await;
    match &mut reply {
        Ok(finished) => conversation.usage.estimated_cost += attempt.end(finished),
        Err(_) => attempt.gave_up(),
    }
    // Paid for, whether or not it wrote one. It says nothing of how full the chat is.
    if let Ok(Ok(response)) = &reply {
        let context = conversation.usage.context_tokens;
        conversation.usage.add(&response.usage);
        conversation.usage.context_tokens = context;
    }
    // What the model itself asked to keep stands in for a note it then failed to write.
    let own = notes.as_deref().map(str::trim).filter(|n| !n.is_empty());
    match reply {
        Ok(Ok(response)) if !response.text().trim().is_empty() || own.is_some() => {
            info!("compacted conversation {id} up to message {point}");
            let mut text = redactions.restore(response.text().trim());
            if let Some(notes) = own {
                text.push_str(&format!("\n\n## Your own notes at that moment\n{notes}"));
            }
            let text = text.trim().to_string();
            conversation.summary = Some(context::Summary {
                text,
                upto: point,
                created_at: Utc::now(),
            });
            // The next reply measures the smaller context afresh.
            conversation.usage.context_tokens = 0;
            if let Err(e) = store::save_conversation(config_dir, conversation) {
                warn!("could not save compacted conversation: {e}");
            }
            if request.unwatched.is_some() {
                eprintln!("cortex: summarized the steps up to message {point}");
            }
            host.emit(ChatEvent::Compacted {
                conversation_id: id,
                upto: point,
            });
            Compaction::Done
        }
        failed => {
            let why = match failed {
                Ok(Ok(_)) => "the model wrote nothing".to_string(),
                Ok(Err(e)) => e.to_string(),
                Err(_) => format!("no reply in {wait} s"),
            };
            warn!("compaction failed ({why}); continuing with tool-result clearing only");
            // A run nobody watches has no log window: its report says why.
            if request.unwatched.is_some() {
                eprintln!("cortex: the earlier steps could not be summarized: {why}");
            }
            host.emit(ChatEvent::Compacted {
                conversation_id: id,
                upto: covered,
            });
            match folding {
                true => Compaction::FoldFailed,
                false => Compaction::Failed,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_core::completion::message::{AssistantContent, AssistantMessage, CallId, ToolName};

    /// A chat with a question for each of `steps`, and that many steps before its answer.
    fn chat(steps: &[usize]) -> Conversation {
        let mut c = Conversation::new("chat-1".into(), None, Some("mock/main".into()));
        for (question, steps) in steps.iter().enumerate() {
            c.messages.push(Message::user("Look into it."));
            for step in 0..*steps {
                let (id, tool) = (
                    format!("c{question}-{step}"),
                    ToolName::new("fs_read").unwrap(),
                );
                let call = AssistantContent::tool_call(&id, tool.clone(), serde_json::json!({}));
                c.messages
                    .push(Message::Assistant(AssistantMessage::new(vec![call])));
                c.messages.push(Message::tool_result(
                    CallId::from_wire(id),
                    tool,
                    "x".repeat(8_000),
                ));
            }
            c.messages.push(Message::assistant("Done."));
        }
        c
    }

    #[test]
    fn the_context_view_gets_the_mark_at_which_the_engine_summarises() {
        for (steps, window, past) in [
            // Older questions: 60 % of the window, or 95 % of the fold's room when that is less.
            (&[20, 20, 20][..], 200_000, Some(120_000)),
            (&[20, 20, 20], 1_000_000, Some(190_000)),
            // One long request has no older question, so only its steps can be folded.
            (&[60], 200_000, Some(190_000)),
            (&[60], 1_000_000, Some(190_000)),
            // Few messages: two exchanges are enough, one leaves nothing older.
            (&[0, 0], 200_000, Some(120_000)),
            (&[0], 200_000, None),
            (&[], 200_000, None),
        ] {
            let mut c = chat(steps);
            assert_eq!(summarizes_past(&c, window), past, "{steps:?} of {window}");
            // What the engine does with the next message, just at the mark and just past it.
            c.messages.push(Message::user("Next"));
            let mut at = |tokens| {
                c.usage.context_tokens = tokens;
                due(&c, window, &TurnRequest::default(), 0).is_some()
            };
            match past {
                Some(past) => assert_eq!((at(past), at(past + 1)), (false, true), "{steps:?}"),
                None => assert!(!at(window), "{steps:?}"),
            }
        }
    }

    #[test]
    fn what_is_summarised_already_moves_the_mark() {
        let mut c = chat(&[0, 0]);
        c.summary = Some(context::Summary {
            text: "note".into(),
            upto: 2,
            created_at: Utc::now(),
        });
        assert_eq!(summarizes_past(&c, 200_000), None);
    }
}
