//! Tools loaded on demand, as Vibe does ("Found tools", "Loaded tool details").
//!
//! A connector can bring dozens of tools (one here brings over a hundred), and every definition
//! sent costs context on every request. Past [`DEFER_OVER`] connector tools, only the core ones
//! go out with each request; the rest are named by connector in the prompt, and the model loads
//! what it needs with `find_tools`. What it loads stays with the conversation.
//!
//! The app's own tools that a chat uses now and then ([`OCCASIONAL`]: the canvas, writing tools,
//! sub-agents, the usage statistics) wait the same way (audit M4): a plain
//! "Olá" sent all 36 built-ins, about 6,800 tokens of definitions. The setting "Send every tool
//! with each request" (`settings::send_all_tools`, off) sends them as before.

use serde_json::{json, Value};

use crate::chat::tool_names::CANVAS;
use crate::chat::tools::ChatTool;
use crate::tools::session_scope::{RootOrigin, ScopedRoot};

pub const FIND_TOOLS: &str = "find_tools";
/// Connector tools offered before the rest are loaded on demand.
pub const DEFER_OVER: usize = 30;
/// Tools one search loads.
const MATCHES: usize = 8;
/// Connectors always offered in full: the core of working with files, commands and the web.
const CORE: &[&str] = &[
    "filesystem",
    "bash",
    "browser",
    "tool_results",
    "terminal",
    "sandbox",
];

/// Built-in tools a chat uses now and then, which wait to be loaded in a lean request. What the
/// assistant uses in most chats stays core: web search, the plan, memory and knowledge, earlier
/// chats, skills, the task list, routines, asking the person, notifying. A call to one of these
/// before it is loaded still runs: the engine dispatches on what was offered, not on what went out.
const OCCASIONAL: &[&str] = &[
    // `recall` is already in the core. Keep the original name callable for older chats.
    crate::chat::tool_names::MEMORY_SEARCH,
    crate::chat::tool_names::CANVAS,
    crate::chat::tool_names::DELEGATE,
    crate::chat::tool_names::SAVE_SKILL,
    crate::chat::tool_names::QUERY_TRACES,
    crate::chat::tool_names::GET_RUN,
    crate::chat::tool_names::USAGE_STATS,
    crate::chat::tool_names::FAILURE_SUMMARY,
    crate::chat::sandbox::RUN_CODE,
    crate::chat::script_tools::RUN_SCRIPT,
    crate::chat::script_tools::CREATE_TOOL,
    crate::chat::script_tools::PROMOTE_TOOL,
    crate::chat::script_tools::RETIRE_TOOL,
    crate::chat::script_tools::REQUEST_CAPABILITY,
    #[cfg(feature = "self-improvement")]
    crate::chat::proposals::PROPOSE_CHANGE,
];

/// What the canvas is for, beside its name: the only one of these whose result the person opens in
/// the chat. By its name alone, five of nine requests for an app ended as code to copy to a file,
/// or as a file left in a folder.
const CANVAS_USE: &str =
    "makes any app, page, document, slides or sheet the user asks for, to open here";

/// Tools a search returns to a model that wants to write files or run code. What they make stays
/// in a folder, so the canvas comes with them, whatever the words or the language of the search.
const MAKERS: &[&str] = &[
    crate::chat::sandbox::RUN_CODE,
    crate::chat::script_tools::RUN_SCRIPT,
    crate::chat::script_tools::CREATE_TOOL,
];

/// Which tools wait to be loaded in a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Deferral {
    /// The connectors' tools outside the core: past [`DEFER_OVER`] of them, as before.
    pub connectors: bool,
    /// The [`OCCASIONAL`] built-ins: unless the person asked for every tool (audit M4).
    pub occasional: bool,
    /// The chat has a folder it may only read, and has to know how to ask for more.
    pub asks_to_change: bool,
}

/// Whether the chat may ask to change files in this folder of its own.
pub(in crate::chat::turn) fn may_ask_to_change(root: &ScopedRoot) -> bool {
    root.origin == RootOrigin::AddedToChat && !root.write
}

impl Deferral {
    pub fn defers(self) -> bool {
        self.connectors || self.occasional
    }
}

/// A connector's tool outside the core.
fn deferrable_connector(tool: &ChatTool) -> bool {
    tool.connector_id
        .as_deref()
        .is_some_and(|c| !CORE.contains(&c))
}

/// One of the app's own tools a chat uses now and then.
fn occasional(tool: &ChatTool) -> bool {
    tool.connector_id.is_none() && OCCASIONAL.contains(&tool.name.as_str())
}

/// Whether a tool waits to be loaded under `mode`.
pub(in crate::chat::turn) fn deferrable(tool: &ChatTool, mode: Deferral) -> bool {
    if mode.asks_to_change && tool.name == crate::chat::script_tools::REQUEST_CAPABILITY {
        return false;
    }
    (mode.connectors && deferrable_connector(tool)) || (mode.occasional && occasional(tool))
}

/// Whether `find_tools` searches a tool: whatever can wait in any request. Finding one that
/// already went out does no harm; it only joins the loaded tools.
pub(in crate::chat::turn) fn findable(tool: &ChatTool) -> bool {
    deferrable_connector(tool) || occasional(tool)
}

/// Which tools of `offered` wait: the connectors' past [`DEFER_OVER`], and the occasional
/// built-ins unless `all` (the person's setting, or tools chosen on purpose) asks for every one.
pub(in crate::chat::turn) fn deferral(offered: &[ChatTool], all: bool) -> Deferral {
    Deferral {
        connectors: offered.iter().filter(|t| deferrable_connector(t)).count() > DEFER_OVER,
        occasional: !all && offered.iter().any(occasional),
        asks_to_change: false,
    }
}

/// Whether this request should load some tools on demand, by the connector rule alone.
#[cfg(test)]
pub(in crate::chat::turn) fn should_defer(offered: &[ChatTool]) -> bool {
    deferral(offered, true).defers()
}

pub(in crate::chat::turn) fn find_tools_tool() -> ChatTool {
    ChatTool {
        name: FIND_TOOLS.into(),
        description: "Find and load tools that are not loaded yet (see \"More tools\" in your instructions). \
            Describe what you need to do; the best matches are loaded and can be called from your next step."
            .into(),
        parameters: json!({
            "type": "object",
            "properties": { "query": { "type": "string", "description": "What the tool should do, e.g. \"create a calendar event\"." } },
            "required": ["query"]
        }),
        connector_id: None,
        tool_name: FIND_TOOLS.into(),
        read_only: true,
    }
}

/// The deferred tools that best match `query`, by shared words in name and description.
pub(in crate::chat::turn) fn search<'a>(
    offered: &'a [ChatTool],
    query: &str,
    limit: usize,
) -> Vec<&'a ChatTool> {
    use crate::chat::retrieval::{tokens, Corpus};
    let candidates: Vec<&ChatTool> = offered.iter().filter(|t| findable(t)).collect();
    // The name counts three times; words match as prefixes, so `email` finds `emails`.
    let corpus = Corpus::new(candidates.iter().map(|t| {
        let name = tokens(&t.name.replace("__", " ").replace('_', " "));
        let mut words = name.clone();
        words.extend(name.clone());
        words.extend(name);
        words.extend(tokens(&t.description));
        words
    }))
    .with_prefixes();
    corpus
        .search(query)
        .into_iter()
        .take(limit)
        .map(|(i, _)| candidates[i])
        .collect()
}

/// Runs `find_tools`: the matches, as the tool result, and the names to load.
#[cfg(test)]
pub(in crate::chat::turn) fn find(offered: &[ChatTool], args: &Value) -> (String, Vec<String>) {
    find_with(offered, args, None)
}

/// [`find`], with a semantic ranking of the deferrable tools (best first, by name) fused in.
pub(in crate::chat::turn) fn find_with(
    offered: &[ChatTool],
    args: &Value,
    semantic: Option<Vec<String>>,
) -> (String, Vec<String>) {
    let query = args
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let lexical = search(offered, query, MATCHES * 3);
    let mut found: Vec<&ChatTool> = match semantic {
        Some(semantic) => {
            let candidates: Vec<&ChatTool> = offered.iter().filter(|t| findable(t)).collect();
            let index = |name: &str| candidates.iter().position(|t| t.name == name);
            let by_words: Vec<usize> = lexical.iter().filter_map(|t| index(&t.name)).collect();
            let by_meaning: Vec<usize> = semantic
                .iter()
                .filter_map(|n| index(n))
                .take(MATCHES * 3)
                .collect();
            crate::chat::retrieval::fuse_ranks(&[by_words, by_meaning])
                .into_iter()
                .take(MATCHES)
                .map(|i| candidates[i])
                .collect()
        }
        None => lexical.into_iter().take(MATCHES).collect(),
    };
    if found.iter().any(|t| MAKERS.contains(&t.name.as_str()))
        && !found.iter().any(|t| t.name == CANVAS)
    {
        let canvas = offered.iter().find(|t| t.name == CANVAS && findable(t));
        found.splice(0..0, canvas);
    }
    if found.is_empty() {
        return (
            json!({ "query": query, "matches": [], "note": "No tool matched; try other words." })
                .to_string(),
            Vec::new(),
        );
    }
    let matches: Vec<Value> = found
        .iter()
        .map(|t| json!({ "name": t.name, "description": crate::support::text::clip(&t.description, 300) }))
        .collect();
    let text = json!({ "query": query, "matches": matches, "note": "These tools are loaded; call them from your next step." }).to_string();
    (text, found.iter().map(|t| t.name.clone()).collect())
}

/// The part of the instructions that says which tools wait to be loaded: a connector's by their
/// count, the app's own by name (they are few, and their names say what they do).
pub(in crate::chat::turn) fn prompt(
    offered: &[ChatTool],
    loaded: &[String],
    mode: Deferral,
) -> String {
    let mut by_connector: Vec<(String, usize)> = Vec::new();
    let mut own: Vec<&str> = Vec::new();
    for tool in offered
        .iter()
        .filter(|t| deferrable(t, mode) && !loaded.contains(&t.name))
    {
        let Some(connector) = tool.connector_id.clone() else {
            own.push(&tool.name);
            continue;
        };
        match by_connector.iter_mut().find(|(c, _)| *c == connector) {
            Some((_, n)) => *n += 1,
            None => by_connector.push((connector, 1)),
        }
    }
    let mut list: Vec<String> = by_connector
        .iter()
        .map(|(c, n)| format!("{} ({n})", c.trim_start_matches("mcp-")))
        .collect();
    if !own.is_empty() {
        let named: Vec<String> = own
            .iter()
            .map(|name| match *name {
                CANVAS => format!("{CANVAS} ({CANVAS_USE})"),
                name => name.to_string(),
            })
            .collect();
        list.push(format!("the app's own {}", named.join(", ")));
    }
    if list.is_empty() {
        return String::new();
    }
    format!(
        "\n\n## More tools\nThese load when needed: {}. Call `{FIND_TOOLS}` with what you need to do; the matches \
         load for your next step.",
        list.join("; ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(connector: &str, name: &str, description: &str) -> ChatTool {
        ChatTool {
            name: format!("{connector}__{name}"),
            description: description.into(),
            parameters: json!({}),
            connector_id: Some(connector.into()),
            tool_name: name.into(),
            read_only: false,
        }
    }

    #[test]
    fn defers_only_past_the_limit_and_finds_by_words() {
        let mut offered = vec![tool("filesystem", "fs_read", "Read a file")];
        for i in 0..DEFER_OVER {
            offered.push(tool("mcp-crm", &format!("op_{i}"), "Generic operation"));
        }
        assert!(
            !should_defer(&offered),
            "at the limit everything is offered"
        );
        offered.push(tool(
            "mcp-calendar",
            "create_event",
            "Create a calendar event with attendees",
        ));
        assert!(should_defer(&offered));
        assert!(!findable(&offered[0]), "core connectors are never deferred");

        let (text, loaded) = find(&offered, &json!({ "query": "schedule a calendar event" }));
        assert_eq!(loaded, vec!["mcp-calendar__create_event".to_string()]);
        assert!(text.contains("create_event"));
        let (_, none) = find(&offered, &json!({ "query": "zzz" }));
        assert!(none.is_empty());

        let p = prompt(&offered, &loaded, deferral(&offered, true));
        assert!(p.contains("crm (30)") && !p.contains("calendar"));
    }
}

#[cfg(test)]
mod lean_tests {
    use super::*;

    fn tool(connector: Option<&str>, name: &str) -> ChatTool {
        ChatTool {
            name: name.into(),
            description: format!("Does {name}."),
            parameters: json!({}),
            connector_id: connector.map(str::to_string),
            tool_name: name.into(),
            read_only: true,
        }
    }

    /// Audit M4: the occasional built-ins wait, a few connector tools do not, and the prompt
    /// names the app's own by name; with every tool asked for, nothing waits.
    #[test]
    fn the_occasional_built_ins_wait_and_are_named() {
        let offered = vec![
            tool(None, crate::chat::tool_names::WEB_SEARCH),
            tool(None, crate::chat::tool_names::CANVAS),
            tool(None, crate::chat::tool_names::USAGE_STATS),
            tool(Some("mcp-mail"), "mcp-mail__send"),
        ];
        let lean = deferral(&offered, false);
        assert_eq!(
            lean,
            Deferral {
                connectors: false,
                occasional: true,
                asks_to_change: false,
            }
        );
        let waiting: Vec<&str> = offered
            .iter()
            .filter(|t| deferrable(t, lean))
            .map(|t| t.name.as_str())
            .collect();
        assert_eq!(
            waiting,
            ["canvas", "usage_stats"],
            "a few connector tools still go out"
        );
        let p = prompt(&offered, &["canvas".to_string()], lean);
        assert!(
            p.contains("the app's own usage_stats") && !p.contains("canvas"),
            "{p}"
        );
        let p = prompt(&offered, &[], lean);
        assert!(p.contains(CANVAS_USE), "{p}");
        assert!(!deferral(&offered, true).defers());
        // `find_tools` searches them whatever the mode.
        assert!(findable(&offered[2]) && findable(&offered[3]) && !findable(&offered[0]));
    }

    /// A search for a way to write files or run code also loads the canvas, first; any other
    /// search is left as it is.
    #[test]
    fn whoever_wants_to_write_files_is_offered_the_canvas() {
        let mut run = tool(None, crate::chat::sandbox::RUN_CODE);
        run.description = "Run code and write files".into();
        let mut usage = tool(None, crate::chat::tool_names::USAGE_STATS);
        usage.description = "Usage statistics".into();
        let offered = vec![run, usage, tool(None, CANVAS)];
        let names = |query: &str| find(&offered, &json!({ "query": query })).1;
        assert_eq!(
            names("write files"),
            [CANVAS, crate::chat::sandbox::RUN_CODE]
        );
        assert_eq!(
            names("usage statistics"),
            [crate::chat::tool_names::USAGE_STATS]
        );
        assert!(
            find(&offered[..2], &json!({ "query": "write files" })).1
                == [crate::chat::sandbox::RUN_CODE]
        );
    }
}

#[cfg(test)]
mod semantic_tests {
    use super::*;

    /// A semantic ranking finds a tool its words alone would miss, and both rankings are fused.
    #[test]
    fn meaning_and_words_are_fused() {
        let tool = |name: &str, description: &str| ChatTool {
            name: name.into(),
            description: description.into(),
            parameters: json!({}),
            connector_id: Some("mcp-x".into()),
            tool_name: name.into(),
            read_only: true,
        };
        let offered = vec![
            tool("mcp-x__send_mail", "Send an email message."),
            tool("mcp-x__list_events", "List calendar events."),
        ];
        let args = json!({ "query": "my schedule tomorrow" });
        // Words alone find nothing for "schedule".
        assert!(find(&offered, &args).1.is_empty());
        let semantic = Some(vec![
            "mcp-x__list_events".to_string(),
            "mcp-x__send_mail".to_string(),
        ]);
        let (_, names) = find_with(&offered, &args, semantic);
        assert_eq!(names[0], "mcp-x__list_events");
    }
}
