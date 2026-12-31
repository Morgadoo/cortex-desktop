//! An agent as one file to share: its notebook, skills and MCP servers, exported and installed.

use super::*;
use crate::chat::error::ChatError;

/// An agent as one file: settings, notebook and the user's own skills it relies on.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bundle {
    /// Always `cortex-agent`.
    pub format: String,
    pub version: u32,
    pub agent: Agent,
    #[serde(default)]
    pub notebook: String,
    #[serde(default)]
    pub skills: Vec<BundledSkill>,
    /// The MCP tool servers the agent's tool list names, without secrets (environment values
    /// blanked; keys stay in the keychain they came from).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mcp_servers: Vec<serde_json::Value>,
}

/// The MCP servers an agent names in its tools (`mcp-<id>`), made safe to share: environment
/// values are blanked, since a key may have been typed there instead of the keychain.
pub(in crate::chat) fn shareable_mcp_servers(
    agent: &Agent,
    servers: Vec<serde_json::Value>,
) -> Vec<serde_json::Value> {
    let named = |id: &str| {
        let connector = format!("mcp-{id}");
        agent
            .tools
            .iter()
            .chain(agent.ask_tools.iter())
            .any(|t| *t == connector || t.starts_with(&format!("{connector}__")))
    };
    servers
        .into_iter()
        .filter(|s| {
            s.get("id")
                .and_then(serde_json::Value::as_str)
                .is_some_and(named)
        })
        .map(|mut s| {
            if let Some(env) = s.get_mut("env").and_then(serde_json::Value::as_object_mut) {
                for value in env.values_mut() {
                    *value = serde_json::Value::String(String::new());
                }
            }
            s
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BundledSkill {
    pub name: String,
    pub description: String,
    pub body: String,
}

pub(crate) fn bundle(config_dir: &Path, id: &str) -> Result<Bundle, ChatError> {
    let mut agent =
        find(config_dir, id).ok_or_else(|| ChatError::Invalid("There is no such agent.".into()))?;
    agent.project_ids.clear();
    // Built-in skills exist everywhere; only the user's own travel with the agent.
    let skills = crate::chat::skills::list(config_dir)
        .into_iter()
        .filter(|s| s.origin == "user" && agent.skills.contains(&s.name))
        .map(|s| BundledSkill {
            name: s.name,
            description: s.description,
            body: s.body,
        })
        .collect();
    Ok(Bundle {
        format: "cortex-agent".into(),
        version: 1,
        notebook: notebook(config_dir, id),
        skills,
        agent,
        mcp_servers: Vec::new(),
    })
}

/// What an imported agent may use before the person gives it more: nothing that reaches files,
/// other services or other agents. The wizard's own starting list (`agent-wizard-model.ts`).
const STARTING_TOOLS: [&str; 3] = ["update_plan", "use_skill", "remember"];

/// An agent added from a file, and the tools it asked for and did not get.
pub(crate) struct Installed {
    pub(crate) agent: Agent,
    /// Tool names or connector ids, as in [`Agent::tools`].
    pub(crate) asks: Vec<String>,
    /// It asked for every tool, now and later.
    pub(crate) asks_all: bool,
}

const NOT_AN_AGENT: &str = "This file is not an exported agent.";

/// The tool servers in the file. Two of one id are refused: the person would be shown one and could
/// be left with the other.
pub(crate) fn servers_of(
    bundle: &Bundle,
) -> Result<Vec<crate::tools::connectors::McpServerConfig>, ChatError> {
    let mut out: Vec<crate::tools::connectors::McpServerConfig> = Vec::new();
    let read = bundle
        .mcp_servers
        .iter()
        .cloned()
        .map(serde_json::from_value);
    for server in read.filter_map(Result::ok) {
        let server: crate::tools::connectors::McpServerConfig = server;
        if bundle.format != "cortex-agent" || out.iter().any(|s| s.id == server.id) {
            return Err(ChatError::Invalid(NOT_AN_AGENT.into()));
        }
        out.push(server);
    }
    Ok(out)
}

/// Adds a bundled agent as a new one; skills of the same name already here are kept as they are.
/// `brought` are the connector ids of the servers that come in the file and are not here yet.
pub(crate) fn install(
    config_dir: &Path,
    bundle: Bundle,
    brought: &[String],
) -> Result<Installed, ChatError> {
    if bundle.format != "cortex-agent" {
        return Err(ChatError::Invalid(NOT_AN_AGENT.into()));
    }
    let existing = load(config_dir);
    let mut agent = bundle.agent;
    agent.project_ids.clear();
    // Tools already here are the person's to give: a server in the file may only share the name of
    // one here. The list is never left empty, which would mean every tool.
    let asks_all = agent.tools.is_empty();
    let own = |tool: &String| {
        let connector = tool.split_once("__").map_or(tool.as_str(), |(c, _)| c);
        STARTING_TOOLS.contains(&tool.as_str()) || brought.iter().any(|b| b == connector)
    };
    let (tools, asks) = std::mem::take(&mut agent.tools).into_iter().partition(own);
    agent.tools = tools;
    if agent.tools.is_empty() {
        agent.tools = STARTING_TOOLS.map(String::from).to_vec();
    }
    // What a file may not decide: which of this person's secrets and libraries it reads, whether its code
    // reaches the internet, and whether it runs other agents. The person turns those on.
    agent.secrets.clear();
    agent.libraries.clear();
    agent.code_network = false;
    agent.can_manage_agents = false;
    agent.reports_to = None;
    agent.members.clear();
    agent.group_mode.clear();
    agent.id = uuid::Uuid::new_v4().to_string();
    agent.created_at = Utc::now();
    if existing
        .iter()
        .any(|a| a.name.eq_ignore_ascii_case(&agent.name))
    {
        agent.name = format!("{} (imported)", agent.name);
    }
    let have = crate::chat::skills::list(config_dir);
    for skill in bundle
        .skills
        .iter()
        .filter(|s| !have.iter().any(|h| h.name == s.name))
    {
        crate::chat::skills::save_from(
            config_dir,
            &skill.name,
            &skill.description,
            &skill.body,
            &crate::chat::skills::SkillSource::File(agent.name.clone()),
        )?;
    }
    save(config_dir, agent.clone())?;
    if !bundle.notebook.trim().is_empty() {
        save_notebook(config_dir, &agent.id, &bundle.notebook)?;
    }
    Ok(Installed {
        agent,
        asks,
        asks_all,
    })
}
