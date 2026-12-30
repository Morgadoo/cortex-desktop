//! Titles for new chats, from the model or from the first message.

use super::*;

/// A message without the composer's directives ("Use a canvas…", "Use the … skill.", quoted
/// selections), which say how to answer rather than what the conversation is about.
pub(in crate::chat::turn) fn strip_directives(text: &str) -> String {
    let mut rest = text.trim_start();
    loop {
        if let Some(r) = rest.strip_prefix("Use a canvas for this.") {
            rest = r.trim_start();
        } else if let Some(r) = rest
            .strip_prefix("Use the \"")
            .and_then(|r| r.split_once("\" skill."))
            .map(|(_, r)| r)
        {
            rest = r.trim_start();
        } else if rest.starts_with("Create ")
            && rest.contains(" with generate_image (")
            && rest.contains("\n\n")
        {
            rest = rest.split_once("\n\n").map_or("", |(_, r)| r).trim_start();
        } else if rest.starts_with("> ") {
            rest = rest.split_once("\n\n").map_or("", |(_, r)| r).trim_start();
        } else {
            break;
        }
    }
    rest.to_string()
}

fn greeting(text: &str) -> bool {
    let words = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    matches!(
        words.as_str(),
        "hi" | "hello"
            | "hey"
            | "good morning"
            | "good evening"
            | "how are you"
            | "hello how are you"
            | "olá"
            | "ola"
            | "oi"
            | "bom dia"
            | "boa tarde"
            | "boa noite"
            | "tudo bem"
            | "como estás"
            | "olá tudo bem"
            | "hola"
            | "buenos días"
            | "bonjour"
            | "salut"
            | "hallo"
            | "guten tag"
            | "مرحبا"
            | "السلام عليكم"
    )
}

/// Skip tool results and whole-message greetings, retaining the opening if there is no topic yet.
fn topic(conversation: &Conversation) -> (usize, String) {
    let mut opening = None;
    for (i, m) in conversation.messages.iter().enumerate() {
        let text = match m {
            Message::User { content } => content.iter().find_map(|c| match c {
                rig_core::completion::message::UserContent::Text(t) => {
                    Some(strip_directives(&t.text))
                }
                _ => None,
            }),
            _ => None,
        };
        if let Some(text) = text {
            if !greeting(&text) {
                return (i, text);
            }
            opening.get_or_insert((i, text));
        }
    }
    opening.unwrap_or_default()
}

pub(super) fn prepare_title(c: &mut Conversation) -> bool {
    // Nothing but this function and the model wrote a title that still reads as the first
    // message: a rename, a branch or a task gives it other words.
    let stand_in = c.stand_in_title && c.title == fallback_title(c);
    if !c.title.is_empty() && !c.greeting_title && !stand_in {
        return false;
    }
    let provisional = greeting(&topic(c).1);
    if c.greeting_title && provisional {
        return false;
    }
    c.greeting_title = provisional;
    c.title = fallback_title(c);
    c.stand_in_title = true;
    true
}

/// The start of the first answer, which often says what the conversation is about when the
/// message itself opens with instructions.
fn first_answer(conversation: &Conversation, start: usize) -> String {
    conversation
        .messages
        .iter()
        .skip(start)
        .find_map(|m| match m {
            Message::Assistant(a) => a.content.iter().find_map(|c| match c {
                rig_core::completion::message::AssistantContent::Text(t) => Some(t.text.clone()),
                _ => None,
            }),
            _ => None,
        })
        .unwrap_or_default()
}

/// The first user message, cut to a sidebar-sized title.
pub(in crate::chat) fn fallback_title(conversation: &Conversation) -> String {
    let line = topic(conversation)
        .1
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .to_string();
    if line.chars().count() > 48 {
        format!("{}…", crate::support::text::clip(&line, 47).trim_end())
    } else if line.is_empty() {
        "New chat".into()
    } else {
        line
    }
}

/// The English name of an interface language, for the title prompt; `None` for a code Cortex
/// has no name for. Portuguese is the European variety, as the interface's translation is.
pub(in crate::chat) fn title_language(code: &str) -> Option<&'static str> {
    let base = code.split(['-', '_']).next().unwrap_or_default();
    Some(match base.to_ascii_lowercase().as_str() {
        "en" => "English",
        "pt" => "European Portuguese",
        "es" => "Spanish",
        "fr" => "French",
        "de" => "German",
        "it" => "Italian",
        "nl" => "Dutch",
        "pl" => "Polish",
        "ja" => "Japanese",
        "zh" => "Chinese",
        "ar" => "Arabic",
        "he" => "Hebrew",
        _ => return None,
    })
}

/// The request for a title: in the interface language when it is known (report 04 Q11, so the
/// sidebar reads in one language), else in the message's.
pub(in crate::chat::turn) fn title_prompt(
    message: &str,
    answer: &str,
    ui_language: Option<&str>,
) -> String {
    let language = ui_language
        .and_then(title_language)
        .unwrap_or("the message's language");
    format!(
        "Write a title of at most 6 words for this conversation, about its subject, in \
         {language}. Name no programming language or \
         technology that the message does not name. Reply with the title only, no quotes.\n\nMessage:\n{message}\n\nStart of the answer:\n{answer}"
    )
}

/// Asks the same model for a short title, falling back to the first message.
pub(super) async fn name_conversation(
    host: Arc<dyn Host>,
    reference: String,
    ui_language: Option<String>,
    conversation: Conversation,
) {
    let Ok(config_dir) = host.config_dir() else {
        return;
    };
    let mut title = fallback_title(&conversation);
    let mut named = false;
    // The whole opening, not the clipped fallback: a message that starts with instructions
    // ("Answer briefly, without tools: …") has its subject after them.
    let (start, subject) = topic(&conversation);
    let message = crate::support::text::clip(subject.trim(), 600);
    let answer = crate::support::text::clip(first_answer(&conversation, start).trim(), 300);
    let prompt = title_prompt(&message, &answer, ui_language.as_deref());
    // Room for models that think before they answer; the title itself is a few words.
    let request = CompletionRequest::new(Message::user(prompt)).max_tokens(600u64);
    // A chat that read confidential content, or whose messages refer to some, is named only by a
    // model here (R5.10).
    let stays = routing::chat_needs(host.as_ref(), &config_dir, &conversation).stay_here();
    let gated =
        crate::chat::artifact_gate::for_chat(&config_dir, &reference, &conversation.title, stays)
            .await;
    let asked = match &gated {
        Ok((model, gate)) => {
            crate::chat::connect::ask_text_gated(&config_dir, model, request, 20, Some(gate)).await
        }
        Err(e) => Err(ChatError::Invalid(e.to_string())),
    };
    if let Ok(text) = asked {
        let text = text.trim().trim_matches(['"', '\'', '*', '#']).trim();
        if !text.is_empty() && text.chars().count() <= 80 {
            title = text.to_string();
            named = true;
        }
    }
    // The conversation may have moved on while the title was written; only the title changes.
    let saved = store::update_conversation(&config_dir, &conversation.id, |latest| {
        // Untitled, or still the first message standing in while the answer ran: the user has not
        // renamed it, so the model's title takes its place.
        let ours = latest.greeting_title == conversation.greeting_title
            && latest.title == conversation.title
            && latest.title == fallback_title(latest);
        if ours {
            latest.title.clone_from(&title);
            // Without a name from a model, the next finished answer asks again.
            latest.stand_in_title = !named;
        }
        ours
    });
    if matches!(saved, Ok(Some(_))) {
        host.emit(ChatEvent::Title {
            conversation_id: conversation.id,
            title,
        });
    }
}

#[test]
fn greeting_title_yields_once_unless_renamed() {
    let mut c = Conversation::new("chat".into(), None, None);
    c.messages.push(Message::user("Olá!"));
    assert!(prepare_title(&mut c));
    c.title = "Saudação e oferta de ajuda".into();
    c.messages.push(Message::assistant("Olá"));
    c.messages.push(Message::user("Tudo bem?"));
    assert!(!prepare_title(&mut c));
    c.messages.push(Message::user("Build a game"));
    let mut renamed = c.clone();
    renamed.greeting_title = false;
    renamed.title = "Mine".into();
    assert!(!prepare_title(&mut renamed));
    assert_eq!(renamed.title, "Mine");
    assert!(prepare_title(&mut c));
    assert_eq!(c.title, "Build a game");
    // The answer finished and the model named the chat.
    c.stand_in_title = false;
    c.messages.push(Message::user("Change it"));
    assert!(!prepare_title(&mut c));
    assert!(!greeting("Olá, cria um jogo"));
}

#[test]
fn a_stand_in_name_is_asked_again_until_an_answer_finishes() {
    let mut c = Conversation::new("chat".into(), None, None);
    c.messages
        .push(Message::user("Plan the dinners for the week"));
    assert!(prepare_title(&mut c));
    // The first answer was stopped, so no real name was written.
    c.messages.push(Message::user("Go on"));
    assert!(prepare_title(&mut c));
    assert_eq!(c.title, "Plan the dinners for the week");
    // A name the person wrote stays, even before any answer finished.
    c.title = "Dinners".into();
    assert!(!prepare_title(&mut c));
    assert_eq!(c.title, "Dinners");
}

/// A title is written after its answer ended, when the person may already have asked again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_title_never_takes_back_what_the_next_reply_saved() {
    let host = Arc::new(crate::chat::host::testing::TestHost::new());
    let dir = host.dir.path().to_path_buf();
    let mut chat = Conversation::new("chat-1".into(), None, Some("mock/main".into()));
    chat.messages.push(Message::user("Plan the dinners"));
    assert!(prepare_title(&mut chat));
    store::save_conversation(&dir, &chat).unwrap();
    let ended = std::sync::atomic::AtomicBool::new(false);
    let lost = std::thread::scope(|s| {
        let reply = s.spawn(|| {
            let mut turn = store::load_conversation(&dir, "chat-1").unwrap();
            let mut lost = 0;
            for i in 0..400 {
                turn.messages.push(Message::assistant(format!("Step {i}")));
                store::save_conversation(&dir, &turn).unwrap();
                std::thread::sleep(std::time::Duration::from_micros(500));
                let saved = store::load_conversation(&dir, "chat-1").unwrap();
                lost += usize::from(saved.messages.len() < turn.messages.len());
            }
            ended.store(true, std::sync::atomic::Ordering::Relaxed);
            lost
        });
        tokio::task::block_in_place(|| {
            let runtime = tokio::runtime::Handle::current();
            while !ended.load(std::sync::atomic::Ordering::Relaxed) {
                let named = chat.clone();
                let host: Arc<dyn Host> = host.clone();
                runtime.block_on(name_conversation(host, "mock/main".into(), None, named));
            }
        });
        reply.join().unwrap()
    });
    assert_eq!(lost, 0, "saves a title took back");
}
