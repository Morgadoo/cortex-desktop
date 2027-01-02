//! The built-ins that save and find what the user told the assistant: memories, knowledge pages, documents and earlier chats.

use super::*;
use crate::chat::artifact_gate::Gate;
use crate::chat::kept_here;
use cortex_artifacts::Classification;

fn visible(m: &memory::Memory, args: &Value, gate: &Gate) -> bool {
    gate.admits(m.class.now())
        && memory::applies(m, args["_project"].as_str(), args["_agent"].as_str())
        && !args["_facts_off"]
            .as_array()
            .is_some_and(|ids| ids.iter().any(|id| id == &m.id))
}

/// The id of the fact that `key` names, when the reader of `gate` may see it.
fn named(
    memories: &memory::Memories,
    key: &str,
    args: &Value,
    gate: &Gate,
) -> Result<String, ChatError> {
    memory::resolve(memories, key)
        .filter(|m| visible(m, args, gate))
        .map(|m| m.id.clone())
        .ok_or_else(|| ChatError::Invalid("No saved fact has that id.".into()))
}

/// `REMEMBER`.
pub(super) async fn remember(config_dir: &Path, args: &Value, gate: &Gate) -> Outcome {
    let str_arg = |key: &str| text_arg(args, key);
    let filing = memory::Filing {
        category: str_arg("category"),
        importance: match str_arg("importance").as_str() {
            "low" => Some(1),
            "high" => Some(3),
            _ => Some(2),
        },
        inferred: args
            .get("inferred")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        conversation: Some(str_arg("conversation")).filter(|c| !c.is_empty()),
        scope: None,
    };
    let scope = match str_arg("scope").as_str() {
        "project" => Some(str_arg("_project"))
            .filter(|p| !p.is_empty())
            .map(|p| memory::project_scope(&p)),
        "agent" => Some(str_arg("_agent"))
            .filter(|a| !a.is_empty())
            .map(|a| format!("agent:{a}")),
        _ => None,
    };
    let filing = memory::Filing { scope, ..filing };
    if let Some(reason) = memory::refuse_sensitive(&memory::load(config_dir), &str_arg("fact")) {
        return err(reason);
    }
    let fact = str_arg("fact");
    let saved = kept_here::change(config_dir, |memories| match args.get("replaces") {
        Some(target) => {
            let id = named(memories, target.as_str().unwrap_or_default(), args, gate)?;
            let (chat, inferred) = (filing.conversation, filing.inferred);
            memory::replace(memories, &id, &fact, "assistant", chat, inferred)
        }
        None => memory::add_filed(memories, &fact, "assistant", filing),
    });
    match saved {
        // The id would tell a model elsewhere that this was known, and is confidential.
        Ok((_, m)) if gate.admits(Classification::Confidential) => {
            ok(format!("Saved as {:.8}.", m.id))
        }
        Ok(_) => ok("Saved."),
        Err(e) => err(e),
    }
}

/// `FORGET`.
pub(super) async fn forget(config_dir: &Path, args: &Value, gate: &Gate) -> Outcome {
    let forgotten = kept_here::change(config_dir, |memories| {
        let id = named(memories, &text_arg(args, "id"), args, gate)?;
        memory::remove(memories, &id);
        Ok(())
    });
    match forgotten {
        Ok(_) => ok("Forgotten."),
        Err(e) => err(e),
    }
}

/// `KNOWLEDGE_WRITE`.
pub(super) async fn knowledge_write(config_dir: &Path, args: &Value, gate: &Gate) -> Outcome {
    let str_arg = |key: &str| text_arg(args, key);
    let mut sources: Vec<String> = args
        .get("sources")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let chat = str_arg("conversation");
    if !chat.is_empty() {
        sources.push(format!("<chat id=\"{chat}\"/>"));
    }
    let id = str_arg("id");
    let pages = crate::chat::knowledge::load(config_dir);
    let named = [id.clone(), str_arg("title")];
    let mut named = (named.iter()).filter_map(|key| crate::chat::knowledge::find(&pages, key));
    if named.any(|page| !gate.admits(page.class.now())) {
        return err("That page cannot be changed from here. Use another title.");
    }
    if let Some(reason) = memory::refuse_sensitive(
        &memory::load(config_dir),
        &format!("{}\n{}", str_arg("title"), str_arg("content")),
    ) {
        return err(reason);
    }
    match crate::chat::knowledge::write(
        config_dir,
        (!id.is_empty()).then_some(id.as_str()),
        &str_arg("title"),
        &str_arg("content"),
        "assistant",
        &sources,
    ) {
        Ok(page) => ok(json!({ "id": page.id, "title": page.title, "saved": true }).to_string()),
        Err(e) => err(e),
    }
}

/// `KNOWLEDGE_READ`.
pub(super) async fn knowledge_read(config_dir: &Path, args: &Value, gate: &Gate) -> Outcome {
    let str_arg = |key: &str| text_arg(args, key);
    let mut pages = crate::chat::knowledge::load(config_dir);
    pages.retain(|p| gate.admits(p.class.now()));
    match crate::chat::knowledge::find(&pages, &str_arg("page")) {
        Some(page) => {
            kept_here::gave(gate, page);
            let sources = match page.named_sources() {
                none if none.is_empty() => "none".into(),
                some => some.join("; "),
            };
            ok(format!(
                "# {}\n\n{}\n\nSources: {sources}",
                page.title, page.body
            ))
        }
        None => err("There is no knowledge page with that id or title."),
    }
}

/// `KNOWLEDGE_SEARCH`.
pub(super) async fn knowledge_search(config_dir: &Path, args: &Value, gate: &Gate) -> Outcome {
    let str_arg = |key: &str| text_arg(args, key);
    let mut pages = crate::chat::knowledge::load(config_dir);
    pages.retain(|p| gate.admits(p.class.now()));
    let hits: Vec<Value> = crate::chat::knowledge::rank(&pages, &str_arg("query"))
            .into_iter()
            .take(5)
            .inspect(|(p, _)| kept_here::gave(gate, *p))
            .map(|(p, _)| json!({ "id": &p.id[..8], "title": p.title, "excerpt": crate::support::text::clip(&p.body, 400) }))
            .collect();
    if hits.is_empty() {
        ok("No knowledge page matches.")
    } else {
        ok(serde_json::to_string_pretty(&hits).unwrap_or_default())
    }
}

/// `READ_DOCUMENT`.
pub(super) async fn read_document(config_dir: &Path, args: &Value, gate: &Gate) -> Outcome {
    let str_arg = |key: &str| text_arg(args, key);
    let wanted = str_arg("document");
    let in_library = str_arg("library");
    let part = args.get("part").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
    match crate::chat::libraries::read_document(config_dir, &in_library, &wanted, part, gate) {
        Ok(text) => ok(text),
        Err(e) => err(e),
    }
}

/// `SEARCH_CHATS`.
pub(super) async fn search_chats(config_dir: &Path, args: &Value, gate: &Gate) -> Outcome {
    let str_arg = |key: &str| text_arg(args, key);
    let query = str_arg("query");
    if query.is_empty() {
        return err("Give a search query.");
    }
    // A project chat the user kept out of its project's sharing is not given to other chats,
    // through this tool either.
    // A chat that read confidential content is given only to a model here (R5.10).
    let kept_out: Vec<String> = crate::chat::index::list(config_dir)
        .into_iter()
        .filter(|s| {
            (s.project_id.is_some() && !s.share_with_project)
                || !gate.chat(&s.title, s.confidential)
        })
        .map(|s| s.id)
        .collect();
    // In a project chat, the project's chats, unless the model asks for everything.
    let project = Some(str_arg("_project")).filter(|p| !p.is_empty() && !everywhere(args));
    let in_scope = |s: &crate::chat::store::ConversationSummary| {
        project
            .as_deref()
            .is_none_or(|p| s.project_id.as_deref() == Some(p))
    };
    let hits: Vec<_> = crate::chat::index::search_chats_in(config_dir, &query, &in_scope)
        .into_iter()
        .filter(|h| !kept_out.contains(&h.id))
        // It may refer to such content without the mark.
        .filter(|h| gate.source_chat(config_dir, &h.id, &h.title))
        .collect();
    if hits.is_empty() {
        let note = if project.is_some() {
            "No conversation of this project matched; try other words, or pass everywhere: true to search all conversations."
        } else {
            "No earlier conversation matched; try other words."
        };
        return ok(json!({ "query": query, "conversations": [], "note": note }).to_string());
    }
    for hit in &hits {
        gate.note_chat(&hit.id, &format!("{}\n{}", hit.title, hit.snippet));
    }
    let rows: Vec<Value> = hits
            .iter()
            .map(|h| json!({ "id": h.id, "title": h.title, "date": h.updated_at.format("%Y-%m-%d").to_string(), "snippet": h.snippet }))
            .collect();
    let scope = if project.is_some() { "project" } else { "all" };
    let mut found = json!({ "query": query, "scope": scope, "conversations": rows });
    if let Some(note) = gate.sentence() {
        found["note"] = Value::String(note);
    }
    ok(serde_json::to_string_pretty(&found).unwrap_or_default())
}

/// Whether `search_chats` was asked to search every conversation.
fn everywhere(args: &Value) -> bool {
    args.get("everywhere")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// `SEARCH_PROJECT`.
pub(super) async fn search_project(config_dir: &Path, args: &Value, gate: &Gate) -> Outcome {
    let str_arg = |key: &str| text_arg(args, key);
    let query = str_arg("query");
    if query.is_empty() {
        return err("Give a search query.");
    }
    // Set by the engine from the chat, never by the model.
    let Some(project) = crate::chat::store::load_projects(config_dir)
        .into_iter()
        .find(|p| p.id == str_arg("_project"))
    else {
        return err("This chat is not in a project; use search_chats instead.");
    };
    let (found, note) = crate::chat::project_search::search(
        config_dir,
        &project,
        &str_arg("_conversation"),
        &query,
        gate,
    )
    .await;
    let results: Vec<Value> = found.iter().map(|f| f.to_json()).collect();
    // What the gate kept back is said before anything else (R5.10).
    let note = match (gate.sentence(), note) {
        (Some(left), Some(note)) => Some(format!("{left} {note}")),
        (left, note) => left.or(note),
    };
    let note = match (results.is_empty(), note) {
        (true, note) => note.unwrap_or_else(|| "Nothing in this project matched; try other words.".into()),
        (false, Some(note)) => note,
        (false, None) => "Cite each result you use by writing its cite tag, as it is, right after the claim it supports.".into(),
    };
    ok(serde_json::to_string_pretty(
        &json!({ "query": query, "project": project.name, "projectId": project.id, "results": results, "note": note }),
    )
    .unwrap_or_default())
}

/// `PROPOSE_DECISION`: files a proposal in the chat's project's decision log, citing the user's
/// message; it waits for the person. The project, chat and message are set by the engine.
/// An answer never says that one which stays here has the same text.
pub(super) fn propose_decision(config_dir: &Path, args: &Value) -> Outcome {
    use crate::chat::decision_log::{cite, stored, Source};
    let str_arg = |key: &str| text_arg(args, key);
    let text = str_arg("text");
    if text.is_empty() {
        return err("Say what was decided.");
    }
    let Some(project) = crate::chat::store::load_projects(config_dir)
        .into_iter()
        .find(|p| p.id == str_arg("_project"))
    else {
        return err("This chat is not in a project, so it has no decision log.");
    };
    let id = str_arg("_conversation");
    let chat = crate::chat::store::load_conversation(config_dir, &id).ok();
    // Also of a chat that was deleted while it answers.
    let source = (!id.is_empty()).then(|| Source {
        chat: id,
        title: chat.as_ref().map(|c| c.title.clone()).unwrap_or_default(),
        message: args
            .get("_message")
            .and_then(Value::as_u64)
            .and_then(|m| usize::try_from(m).ok()),
    });
    let model = chat.as_ref().and_then(|c| c.model.clone());
    let artifacts = crate::chat::artifacts::ArtifactStore::local(config_dir);
    let mut log = match stored::load(&artifacts, &project.id) {
        Ok(log) => log,
        Err(e) => return err(format!("The decision log could not be read: {e}")),
    };
    let (chats, now) = (kept_here::Chats::now(config_dir), chrono::Utc::now());
    let Some(id) = log.propose_beside(&chats, &text, source, model.clone(), now) else {
        return ok(
            "Nothing added: this decision is already in the log, was declined by the user, or \
             many proposals are waiting. Do not propose it again.",
        );
    };
    let author = stored::Author::Cortex { model };
    if let Err(e) = stored::save(&artifacts, &project, &log, author, "Proposed") {
        return err(format!("The decision could not be proposed: {e}"));
    }
    ok(format!(
        "Proposed {}. It is not decided yet: it waits for the user to accept it on the project's \
         Decisions tab. Tell them in one short sentence.",
        cite(&id)
    ))
}

/// `RECALL` and its original name `MEMORY_SEARCH`.
pub(super) async fn memory_search(config_dir: &Path, args: &Value, gate: &Gate) -> Outcome {
    let str_arg = |key: &str| text_arg(args, key);
    let mut memories = memory::load(config_dir);
    memories.items.retain(|m| visible(m, args, gate));
    let project = Some(str_arg("_project")).filter(|p| !p.is_empty());
    let agent = Some(str_arg("_agent")).filter(|a| !a.is_empty());
    let found: Vec<String> = memory::search(
        &memories,
        &str_arg("query"),
        project.as_deref(),
        agent.as_deref(),
    )
    .into_iter()
    .take(15)
    .inspect(|m| kept_here::gave(gate, *m))
    .map(|m| {
        format!(
            "- {:.8}: {} [{}; {}; {}]",
            m.id,
            m.text,
            m.source,
            m.confidence,
            m.created_at.date_naive()
        )
    })
    .collect();
    if found.is_empty() {
        ok("No saved fact matches.")
    } else {
        ok(found.join("\n"))
    }
}
