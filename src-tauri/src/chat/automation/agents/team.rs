//! Agents together: the team and group prompts, messages between agents, shared files and routing a message to the right agent.

use super::*;
use crate::chat::error::ChatError;

/// The agents another agent (or the assistant) can hand tasks to.
pub(in crate::chat) fn team_prompt(agents: &[Agent], except: Option<&str>) -> Option<String> {
    let team: Vec<String> = agents
        .iter()
        .filter(|a| Some(a.id.as_str()) != except)
        .map(|a| {
            format!(
                "- **{}**: {}",
                a.label(),
                if a.description.trim().is_empty() {
                    "no description"
                } else {
                    a.description.trim()
                }
            )
        })
        .collect();
    if team.is_empty() {
        return None;
    }
    Some(format!(
        "\n\n## Your team\nThese agents can take tasks through `delegate`: set a task's `agent` to the \
         agent's name and it works on it with its own instructions and model, then reports back.\n{}",
        team.join("\n")
    ))
}

/// The tool an agent (or the assistant) uses to write to another agent (OpenBot's messages
/// between agents): the other agent answers in a chat of its own, which the user can open.
pub const MESSAGE_AGENT: &str = "message_agent";
/// Messages in flight inside messages: an agent writing to one that writes back stops here.
pub const MAX_MESSAGE_DEPTH: usize = 2;
/// Characters of each shared file passed along.
pub(super) const SHARED_FILE_CHARS: usize = 60_000;

/// What the receiving agent gets: who wrote, the message, and the shared files' text.
pub(in crate::chat) fn message_text(
    from: &str,
    message: &str,
    files: &[(String, String)],
) -> String {
    let mut out = format!("Message from {from}:\n\n{}", message.trim());
    for (name, text) in files {
        let text: String = crate::support::text::clip(text, SHARED_FILE_CHARS);
        out.push_str(&format!(
            "\n\n<attachment name=\"{name}\">\n{text}\n</attachment>"
        ));
    }
    out.push_str("\n\nReply to them directly; your reply is passed back.");
    out
}

/// Reads the files an agent shares, text only, through the Filesystem connector in the sending
/// session's `scope`: the same folders and refusals as the file tools (the session's own folders,
/// then the ones open to every chat; the app's own data, symlinks out and `..` refused), so a
/// message cannot carry a file the session could not read itself. A relative path starts in the
/// session's first folder.
pub(in crate::chat) async fn read_shared(
    paths: &[String],
    registry: &crate::tools::registry::ToolRegistry,
    scope: &crate::tools::session_scope::SessionScope,
) -> Result<Vec<(String, String)>, ChatError> {
    use crate::tools::registry::Connector as _;
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let files = registry
        .connectors()
        .into_iter()
        .find(|c| c.id() == "filesystem")
        .filter(|_| registry.is_connector_enabled("filesystem"))
        .ok_or_else(|| {
            ChatError::Invalid("Sharing files needs the Filesystem connector.".into())
        })?;
    let mut out = Vec::new();
    for p in paths.iter().take(5) {
        let read = files
            .invoke_in("fs_read", serde_json::json!({ "path": p }), scope)
            .await
            .map_err(|e| ChatError::Invalid(format!("could not read {p}: {e}")))?;
        if read["binary"].as_bool() != Some(false) {
            return Err(ChatError::Invalid(format!("{p} is not a text file.")));
        }
        let text = read["content"]["content"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let name = Path::new(read["path"].as_str().unwrap_or(p))
            .file_name()
            .map_or_else(|| p.clone(), |n| n.to_string_lossy().into_owned());
        out.push((name, text));
    }
    Ok(out)
}

/// The name of an agent's own library, as the catalog has it. Not "{0} files", which is a count
/// there.
const OWN_FILES: &str = "Files of the agent {0}";

/// The agent's own files: a library named for it, made and given to it on first use.
pub(in crate::chat) fn files_library(
    config_dir: &Path,
    id: &str,
) -> Result<crate::chat::libraries::Library, ChatError> {
    let mut agent =
        find(config_dir, id).ok_or_else(|| ChatError::Invalid("No such agent.".into()))?;
    let all = crate::chat::libraries::list(config_dir);
    let own: Vec<_> = all
        .iter()
        .filter(|l| agent.libraries.contains(&l.id))
        .collect();
    if let Some(first) = own.first() {
        // It keeps the name it was made with, whatever language the window has now.
        let mut names = crate::chat::ui_language::in_every_language(config_dir, OWN_FILES);
        names.push("{0} files".into());
        let names: Vec<_> = names
            .iter()
            .map(|n| n.replace("{0}", &agent.name))
            .collect();
        let made = own.iter().find(|l| names.contains(&l.name));
        return Ok((*made.unwrap_or(first)).clone());
    }
    let ui_text = crate::chat::ui_language::shown_text(config_dir);
    let name = match ui_text("Files of the agent {0}") {
        // English, or a language without the translation.
        name if name == OWN_FILES => format!("{} files", agent.name),
        name => name.replace("{0}", &agent.name),
    };
    let about = ui_text("Context for the agent {0}: it searches these before answering.");
    let library =
        crate::chat::libraries::create(config_dir, &name, &about.replace("{0}", &agent.name))?;
    agent.libraries.push(library.id.clone());
    save(config_dir, agent)?;
    Ok(library)
}

/// Whether new chats are handed to the best-suited agent (Osaurus's orchestrator).
pub(in crate::chat) fn routing_enabled(config_dir: &Path) -> bool {
    crate::chat::at_rest::read_to_string(chat_dir(config_dir).join("agent-routing.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("enabled").and_then(serde_json::Value::as_bool))
        .unwrap_or(false)
}

pub(in crate::chat) fn set_routing(config_dir: &Path, enabled: bool) -> Result<(), ChatError> {
    crate::chat::store::write_json(
        &chat_dir(config_dir).join("agent-routing.json"),
        &serde_json::json!({ "enabled": enabled }),
    )
    .map_err(String::from)
    .map_err(ChatError::Invalid)
}

/// The question that picks an agent for a new chat.
pub(in crate::chat) fn route_prompt(agents: &[Agent], message: &str) -> String {
    let list: Vec<String> = agents
        .iter()
        .map(|a| {
            format!(
                "- {}: {}",
                a.label(),
                if a.description.trim().is_empty() {
                    "no description"
                } else {
                    a.description.trim()
                }
            )
        })
        .collect();
    format!(
        "A user starts a chat with this message:\n\n{}\n\nThese agents could take it:\n{}\n\nWhich one is clearly \
         the best fit? Reply with only its name, exactly as written, or with `none` when the message \
         is general, small talk, or no agent fits better than a general assistant.",
        crate::support::text::clip(message, 2_000),
        list.join("\n")
    )
}

/// The agent a routing reply names, if any.
pub(in crate::chat) fn parse_route<'a>(agents: &'a [Agent], reply: &str) -> Option<&'a Agent> {
    let line = reply
        .trim()
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .trim_matches(['`', '*', '"', '\'', '.'])
        .trim();
    if line.eq_ignore_ascii_case("none") || line.is_empty() {
        return None;
    }
    by_name(agents, line).or_else(|| {
        agents
            .iter()
            .filter(|a| line.to_lowercase().contains(&a.name.to_lowercase()))
            .max_by_key(|a| a.name.len())
    })
}

/// What a group's host is told: its members, and how to run them.
pub(in crate::chat) fn group_prompt(agents: &[Agent], group: &Agent) -> Option<String> {
    let members: Vec<&Agent> = group
        .members
        .iter()
        .filter_map(|id| agents.iter().find(|a| &a.id == id && a.id != group.id))
        .collect();
    if members.is_empty() {
        return None;
    }
    let mode = match group.group_mode.as_str() {
        "sequential" => "sequential",
        "debate" => "debate",
        _ => "parallel",
    };
    let how = match mode {
        "sequential" => "one after another, each building on the reports before it, in the order listed",
        "debate" => "all at once, then a second round where each answers the others; say where they converged and where they still disagree",
        _ => "all at once, each on its own",
    };
    let list: Vec<String> = members
        .iter()
        .map(|a| {
            format!(
                "- **{}**: {}",
                a.label(),
                if a.description.trim().is_empty() {
                    "no description"
                } else {
                    a.description.trim()
                }
            )
        })
        .collect();
    Some(format!(
        "\n\n## Your group\nYou host a group of agents. For each request, unless it is small talk or a \
         question about the group itself, call `delegate` once with `mode: \"{mode}\"` and one task per \
         member below, in this order, with `agent` set to the member's name. Each task restates the \
         request and what that member should contribute, so it stands alone. The members work {how}. \
         Then answer from their reports: name who said what, show where they agree and differ, and \
         end with your conclusion.\n{}",
        list.join("\n")
    ))
}

/// Finds an agent by name (any case) or id; a label with its title (`João [3D Artist]`) works too.
pub(in crate::chat) fn by_name<'a>(agents: &'a [Agent], name: &str) -> Option<&'a Agent> {
    let name = name.trim();
    let bare = match name.rsplit_once(" [") {
        Some((n, rest)) if rest.ends_with(']') => n.trim(),
        _ => name,
    };
    agents.iter().find(|a| {
        a.id == name || a.name.eq_ignore_ascii_case(name) || a.name.eq_ignore_ascii_case(bare)
    })
}
