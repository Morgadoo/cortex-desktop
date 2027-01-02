//! Agents: named assistants with their own persona, model, tools and standing tasks.
//!
//! The workforce: each agent is a reusable configuration a conversation or a scheduled task runs
//! under. Its instructions replace the generic persona, its model overrides the composer's, and
//! its tool list narrows what it may use. Saved in `<config>/chat/agents.json`.

use crate::chat::error::ChatError;
use crate::support::settings_file::SettingsFile;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::chat::store::{chat_dir, valid_id};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Agent {
    pub id: String,
    pub name: String,
    /// Its job title ("3D Artist", "QA Lead"), shown next to its name: the role that sets its
    /// responsibilities in the team.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<String>", optional))]
    pub title: String,
    /// An emoji or one or two letters.
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub description: String,
    /// Who the agent is and how it works; replaces the generic assistant persona.
    #[serde(default)]
    pub instructions: String,
    /// `vendor/model`; the composer's model when empty.
    #[serde(default)]
    pub model: Option<String>,
    /// Tool names (`web_search`) or connector ids (`filesystem`) it may use; all when empty.
    #[serde(default)]
    pub tools: Vec<String>,
    /// Skills it may load; all enabled ones when empty.
    #[serde(default)]
    pub skills: Vec<String>,
    /// Tools (names or connector ids) that always ask before running for this agent, whatever
    /// the approval mode: the "Ask" level of a tool policy (allowed / ask / blocked).
    #[serde(default)]
    pub ask_tools: Vec<String>,
    /// Think longer by default.
    #[serde(default)]
    pub think: bool,
    /// The model to switch to when the main one fails (a provider down, out of credit).
    #[serde(default)]
    pub fallback_model: Option<String>,
    /// US dollars this agent may spend in a calendar month; no limit when `None`.
    #[serde(default)]
    pub monthly_budget: Option<f64>,
    /// Prompts offered on the agent's new-chat page (Open WebUI's prompt suggestions).
    #[serde(default)]
    pub starters: Vec<String>,
    /// Libraries the agent searches before answering, by id.
    #[serde(default)]
    pub libraries: Vec<String>,
    /// Vault secrets it may use, by name (besides those marked for everywhere).
    #[serde(default)]
    pub secrets: Vec<String>,
    /// A short reminder added to the newest message on every request (Onyx's per-turn
    /// reminder), for rules the agent must not drift from in long chats.
    #[serde(default)]
    pub reminder: String,
    /// The agents this one hosts as a group (LobeHub's agent groups), by id; empty for a single
    /// agent. A group answers by handing each request to its members, then writing the result.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<Vec<String>>", optional))]
    pub members: Vec<String>,
    /// How the members work: `parallel`, `sequential` or `debate`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<String>", optional))]
    pub group_mode: String,
    /// Its code may reach the internet (to install packages into its own environment).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<bool>", optional))]
    pub code_network: bool,
    /// It runs an organization (a manager or "CEO" agent): it may create, change and remove the
    /// agents under it with `manage_agents`. Off unless the user turns it on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<bool>", optional))]
    pub can_manage_agents: bool,
    /// The agent this one reports to, by id: the manager that created it or took it on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub reports_to: Option<String>,
    /// Local project links for navigation only. They grant no access to project data.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<Vec<String>>", optional))]
    pub project_ids: Vec<String>,
    /// Its machine (R6.3): set when the agent has one. Written only by the machine commands
    /// (`agents::machine`); saving the agent keeps whatever is stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub machine: Option<crate::chat::machines::MachineConfig>,
    /// The classification its runs' results get (R6.8); `None`: the person's default for new
    /// artifacts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    #[schemars(with = "Option<String>")]
    pub results_classification: Option<cortex_artifacts::Classification>,
    /// Its runs keep the text files they write as artifacts, besides the report (R6.8). Off: the
    /// report only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "typescript", ts(as = "Option<bool>", optional))]
    pub keep_run_files: bool,
    pub created_at: DateTime<Utc>,
}

impl Agent {
    /// Its name with its title, as the team sees it: `João [3D Artist]`.
    pub(crate) fn label(&self) -> String {
        if self.title.trim().is_empty() {
            self.name.clone()
        } else {
            format!("{} [{}]", self.name, self.title.trim())
        }
    }

    /// What its title means for how it works, for its own prompt; empty without a title.
    pub(in crate::chat) fn role_prompt(&self) -> String {
        let title = self.title.trim();
        if title.is_empty() {
            return String::new();
        }
        format!(
            "Your title is **{title}**. It is your role in the team and sets your responsibilities: \
             own what a {title} owns, decide what is yours to decide, hold the standards of the role, \
             and hand what belongs to another role to the agent who holds it.\n\n"
        )
    }
}

const AGENTS_FILE: SettingsFile<Vec<Agent>> = SettingsFile::sealed("chat/agents.json");

pub(crate) fn load(config_dir: &Path) -> Vec<Agent> {
    AGENTS_FILE.load(config_dir)
}

/// Project roles require explicit submission with their owner and execution choices.
pub(in crate::chat) fn standalone(
    team: &[Agent],
    projects: &[crate::chat::store::Project],
) -> Vec<Agent> {
    team.iter()
        .filter(|a| !projects.iter().any(|p| p.agent_ids.contains(&a.id)))
        .cloned()
        .collect()
}

pub(in crate::chat) fn standalone_team(dir: &Path) -> Vec<Agent> {
    standalone(&load(dir), &crate::chat::store::load_projects(dir))
}

pub fn find(config_dir: &Path, id: &str) -> Option<Agent> {
    load(config_dir).into_iter().find(|a| a.id == id)
}

/// Saves the agent. Its `machine` stays as stored: the editor does not know it, and only the
/// machine commands may say an agent has one (a new agent has none).
pub(crate) fn save(config_dir: &Path, mut agent: Agent) -> Result<Vec<Agent>, ChatError> {
    if !valid_id(&agent.id) {
        return Err(ChatError::Invalid("invalid agent id".into()));
    }
    if agent.name.trim().is_empty() {
        return Err(ChatError::Invalid("An agent needs a name.".into()));
    }
    let mut agents = load(config_dir);
    agent.machine = agents
        .iter()
        .find(|a| a.id == agent.id)
        .and_then(|a| a.machine.clone());
    match agents.iter_mut().find(|a| a.id == agent.id) {
        Some(existing) => {
            crate::chat::versions::keep(config_dir, "agents", &agent.id, &*existing, &agent)?;
            *existing = agent;
        }
        None => agents.push(agent),
    }
    AGENTS_FILE.save(config_dir, &agents)?;
    Ok(agents)
}

/// Removes the agent and, unless `keep_tasks`, the scheduled tasks that run as it: left behind,
/// they would run as an agent that no longer exists (R6.7, where the wizard creates them).
pub(crate) fn delete(
    config_dir: &Path,
    id: &str,
    keep_tasks: bool,
) -> Result<Vec<Agent>, ChatError> {
    let mut agents = load(config_dir);
    agents.retain(|a| a.id != id);
    AGENTS_FILE.save(config_dir, &agents)?;
    cortex_store::activity_days::forget(
        config_dir,
        |e| matches!(&e.source, cortex_store::activity_days::Source::Run {agent: Some(agent), ..} if agent == id),
    );
    if !keep_tasks {
        for task in crate::chat::tasks::load(config_dir) {
            if task.agent_id.as_deref() == Some(id) {
                crate::chat::tasks::delete(config_dir, &task.id)?;
            }
        }
    }
    Ok(agents)
}

/// Whether `agent` may use the tool `name` (`connector__tool` or a built-in name).
pub fn allows(agent: &Agent, name: &str) -> bool {
    if agent.tools.is_empty() {
        return true;
    }
    // A group works through its members.
    if !agent.members.is_empty() && name == crate::chat::builtins::DELEGATE {
        return true;
    }
    // A manager reaches its team: it writes to its reports and hands them work.
    if agent.can_manage_agents && (name == MESSAGE_AGENT || name == crate::chat::builtins::DELEGATE)
    {
        return true;
    }
    // Libraries given to the agent come with the tools that read them.
    if !agent.libraries.is_empty() && matches!(name, "search_library" | "read_document") {
        return true;
    }
    let connector = name.split_once("__").map_or(name, |(c, _)| c);
    agent.tools.iter().any(|t| t == name || t == connector)
}

/// Whether the agent's policy says to ask before every use of `tool`.
pub(in crate::chat) fn asks_first(agent: &Agent, tool: &str) -> bool {
    agent.ask_tools.iter().any(|t| covers(t, tool))
}

/// Whether a choice about `listed`, a tool or a connector, is about `tool`. One about writing or
/// editing files, which may be older than moving and deleting them, is about those too.
pub(in crate::chat) fn covers(listed: &str, tool: &str) -> bool {
    let of_connector = |rest: &str| rest.starts_with("__");
    listed == tool
        || tool.strip_prefix(listed).is_some_and(of_connector)
        || (matches!(tool, "filesystem__fs_move" | "filesystem__fs_delete")
            && matches!(listed, "filesystem__fs_write" | "filesystem__fs_edit"))
}

#[test]
fn a_choice_about_writing_files_is_about_moving_and_deleting_them() {
    for tool in ["filesystem__fs_move", "filesystem__fs_delete"] {
        assert!(covers("filesystem__fs_write", tool) && covers("filesystem", tool));
        assert!(!covers("filesystem__fs_read", tool) && !covers("file", tool));
    }
    assert!(!covers("filesystem__fs_write", "filesystem__fs_edit"));
}

mod budget;
mod bundles;
mod drafting;
pub(crate) mod machine;
mod needs;
mod notebook;
pub(crate) mod restore_points;
mod team;
mod templates;
pub use budget::*;
pub use bundles::*;
pub(in crate::chat) use drafting::*;
pub(in crate::chat) use needs::{local_decisor, needs};
pub use needs::{AgentNeeds, Connection};
pub use notebook::*;
pub use team::*;
pub(in crate::chat) use templates::*;

#[cfg(test)]
mod group_tests {
    use super::*;

    /// A registry with the Filesystem connector and nothing open to every chat, and the scope
    /// of a Code chat in `dir`.
    fn chat_in(dir: &std::path::Path) -> (crate::tools::registry::ToolRegistry, SessionScope) {
        let registry = crate::tools::registry::ToolRegistry::new();
        registry.register(crate::tools::connectors::FilesystemConnector::new(
            Vec::new(),
            false,
        ));
        let scope = SessionScope {
            roots: vec![crate::tools::session_scope::ScopedRoot {
                folder: dir.into(),
                write: true,
                shell: true,
                origin: crate::tools::session_scope::RootOrigin::ChatFolder,
            }],
            ..SessionScope::global()
        };
        (registry, scope)
    }

    use crate::tools::session_scope::SessionScope;

    #[tokio::test]
    async fn messages_carry_shared_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("notes.md"), "Budget: 40k").unwrap();
        let (registry, scope) = chat_in(dir.path());
        let files = read_shared(&["notes.md".into()], &registry, &scope)
            .await
            .unwrap();
        assert_eq!(files, [("notes.md".to_string(), "Budget: 40k".to_string())]);
        // Without a folder of its own, the session has nothing to share from.
        assert!(
            read_shared(&["notes.md".into()], &registry, &SessionScope::global())
                .await
                .is_err()
        );
        assert!(read_shared(&["missing.md".into()], &registry, &scope)
            .await
            .is_err());
        let text = message_text("Researcher", "Check the budget.", &files);
        assert!(
            text.starts_with("Message from Researcher:")
                && text.contains("<attachment name=\"notes.md\">\nBudget: 40k")
                && text.ends_with("passed back.")
        );
    }

    /// Its name is in the window's language, and it is still found after that changes, before
    /// another library that the person gave the agent.
    #[test]
    fn an_agents_own_library_is_named_and_found_in_any_language() {
        use crate::chat::ui_language::{remember_shown, untranslated};
        for (code, name) in [
            ("", "Ana files"),
            ("it", "Ana files"),
            ("pt", "Ficheiros do agente Ana"),
            ("ar", "ملفات الوكيل Ana"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let given = crate::chat::libraries::create(dir.path(), "Given", "").unwrap();
            let agent = Agent {
                id: "a1".into(),
                name: "Ana".into(),
                ..Default::default()
            };
            save(dir.path(), agent).unwrap();
            remember_shown(dir.path(), code);
            let own = files_library(dir.path(), "a1").unwrap();
            assert_eq!(own.name, name, "{code}");
            let mut agent = find(dir.path(), "a1").unwrap();
            agent.libraries.insert(0, given.id);
            save(dir.path(), agent).unwrap();
            for later in ["de", ""] {
                remember_shown(dir.path(), later);
                let found = files_library(dir.path(), "a1").unwrap();
                assert_eq!(
                    found.id, own.id,
                    "made in {code:?}, looked for in {later:?}"
                );
            }
        }
        for english in [
            "Files of the agent {0}",
            "Context for the agent {0}: it searches these before answering.",
        ] {
            assert_eq!(untranslated(english), Vec::<&str>::new());
        }
    }

    #[test]
    fn agents_get_their_own_files_library() {
        let dir = tempfile::tempdir().unwrap();
        let agent = Agent {
            id: "a1".into(),
            name: "Researcher".into(),
            created_at: Utc::now(),
            ..Default::default()
        };
        save(dir.path(), agent).unwrap();
        let first = files_library(dir.path(), "a1").unwrap();
        assert_eq!(first.name, "Researcher files");
        assert_eq!(
            files_library(dir.path(), "a1").unwrap().id,
            first.id,
            "made once"
        );
        assert_eq!(find(dir.path(), "a1").unwrap().libraries, [first.id]);
        assert!(files_library(dir.path(), "nope").is_err());
    }

    #[test]
    fn new_chats_route_to_the_named_agent() {
        let make = |id: &str, name: &str| Agent {
            id: id.into(),
            name: name.into(),
            ..Default::default()
        };
        let all = vec![
            make("a", "Researcher"),
            make("b", "Code Reviewer"),
            make("c", "Code"),
        ];
        assert_eq!(
            parse_route(&all, "Code Reviewer").map(|a| a.id.as_str()),
            Some("b")
        );
        assert_eq!(
            parse_route(&all, "**researcher**\n").map(|a| a.id.as_str()),
            Some("a")
        );
        assert_eq!(
            parse_route(&all, "The best fit is Code Reviewer.").map(|a| a.id.as_str()),
            Some("b"),
            "the longest name mentioned wins"
        );
        assert!(parse_route(&all, "none").is_none());
        assert!(parse_route(&all, "Translator").is_none());
        assert!(route_prompt(&all, "Review my PR").contains("- Code Reviewer: no description"));
        let dir = tempfile::tempdir().unwrap();
        assert!(!routing_enabled(dir.path()));
        set_routing(dir.path(), true).unwrap();
        assert!(routing_enabled(dir.path()));
    }

    #[test]
    fn groups_host_their_members() {
        let make = |id: &str, name: &str| Agent {
            id: id.into(),
            name: name.into(),
            description: format!("{name} work"),
            ..Default::default()
        };
        let all = vec![
            make("a", "Researcher"),
            make("b", "Critic"),
            make("g", "Board"),
        ];
        let mut group = all[2].clone();
        assert!(group_prompt(&all, &group).is_none(), "no members, no group");
        group.members = vec!["b".into(), "a".into(), "g".into(), "missing".into()];
        group.group_mode = "debate".into();
        group.tools = vec!["web_search".into()];
        let p = group_prompt(&all, &group).unwrap();
        assert!(
            p.contains("mode: \"debate\"")
                && p.find("Critic").unwrap() < p.find("Researcher").unwrap(),
            "{p}"
        );
        assert!(!p.contains("**Board**"), "a group is not its own member");
        assert!(
            allows(&group, crate::chat::builtins::DELEGATE),
            "a group may always delegate"
        );
        assert!(!allows(
            &Agent {
                tools: vec!["web_search".into()],
                ..Default::default()
            },
            crate::chat::builtins::DELEGATE
        ));
    }

    #[tokio::test]
    async fn a_shared_file_outside_the_session_is_refused() {
        let (mine, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::write(mine.path().join("plan.md"), "ours").unwrap();
        std::fs::write(other.path().join("secret.md"), "theirs").unwrap();
        let (registry, scope) = chat_in(mine.path());
        let inside = mine.path().join("plan.md").display().to_string();
        let files = read_shared(&[inside], &registry, &scope).await.unwrap();
        assert_eq!(files, [("plan.md".to_string(), "ours".to_string())]);
        let outside = other.path().join("secret.md").display().to_string();
        let refused = read_shared(&[outside], &registry, &scope).await;
        assert!(
            matches!(&refused, Err(ChatError::Invalid(m)) if m.contains("outside")),
            "{refused:?}"
        );
        // A symlink in the session's folder that leads out is refused too.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(other.path(), mine.path().join("door")).unwrap();
            assert!(read_shared(&["door/secret.md".into()], &registry, &scope)
                .await
                .is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    /// A daily task that runs as `agent`.
    fn task_of(id: &str, agent: Option<&str>) -> crate::chat::tasks::Task {
        crate::chat::tasks::Task {
            id: id.into(),
            title: "Morning summary".into(),
            prompt: "Summarise my email.".into(),
            frequency: crate::chat::tasks::Frequency::Daily {
                time: "08:00".into(),
            },
            agent_id: agent.map(str::to_string),
            model: None,
            enabled: true,
            allow_changes: false,
            act_outside: None,
            act_outside_asked: None,
            saved_by_person: false,
            connections: Vec::new(),
            created_at: chrono::Utc::now(),
            last_run: None,
            last_conversation: None,
            last_status: None,
            next_run: None,
            seen: None,
            reply_in: None,
            webhook: None,
            comments: Vec::new(),
            policy: Default::default(),
            runs: Vec::new(),
        }
    }

    #[test]
    fn deleting_an_agent_deletes_its_scheduled_tasks_unless_kept() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        for id in ["mail", "other"] {
            super::save(
                d,
                super::Agent {
                    id: id.into(),
                    name: id.into(),
                    ..Default::default()
                },
            )
            .unwrap();
        }
        crate::chat::tasks::save(d, task_of("t1", Some("mail"))).unwrap();
        crate::chat::tasks::save(d, task_of("t2", Some("other"))).unwrap();
        crate::chat::tasks::save(d, task_of("t3", None)).unwrap();
        super::delete(d, "mail", false).unwrap();
        let left: Vec<String> = crate::chat::tasks::load(d)
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(left, vec!["t2", "t3"], "only the deleted agent's task goes");
        // Kept on request: the task stays (and can be pointed at another agent).
        super::delete(d, "other", true).unwrap();
        assert_eq!(crate::chat::tasks::load(d).len(), 2);
        assert!(super::load(d).is_empty());
    }

    #[test]
    fn agents_travel_as_bundles() {
        let from = tempfile::tempdir().unwrap();
        crate::chat::skills::save(
            from.path(),
            "triage-inbox",
            "Use when sorting email.",
            "1. Read.\n2. Sort.",
        )
        .unwrap();
        let agent = Agent {
            id: "a1".into(),
            name: "Inbox helper".into(),
            avatar: "📬".into(),
            description: String::new(),
            instructions: "Sort mail.".into(),
            model: None,
            tools: vec![],
            skills: vec!["triage-inbox".into(), "data-analysis".into()],
            ask_tools: vec![],
            think: false,
            fallback_model: None,
            monthly_budget: Some(5.0),
            starters: Vec::new(),
            libraries: Vec::new(),
            secrets: Vec::new(),
            reminder: String::new(),
            members: Vec::new(),
            group_mode: String::new(),
            code_network: false,
            title: String::new(),
            can_manage_agents: false,
            reports_to: None,
            machine: None,
            results_classification: None,
            keep_run_files: false,
            project_ids: vec!["garden".into(), "office".into()],
            created_at: Utc::now(),
        };
        save(from.path(), agent).unwrap();
        save_notebook(from.path(), "a1", "Boss emails first.").unwrap();
        let b = bundle(from.path(), "a1").unwrap();
        assert_eq!(
            find(from.path(), "a1").unwrap().project_ids,
            ["garden", "office"]
        );
        assert!(b.agent.project_ids.is_empty());
        assert_eq!(
            b.skills.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            ["triage-inbox"],
            "built-in skills stay behind"
        );
        let json = serde_json::to_string(&b).unwrap();

        let to = tempfile::tempdir().unwrap();
        let installed = install(to.path(), serde_json::from_str(&json).unwrap(), &[])
            .unwrap()
            .agent;
        assert_ne!(installed.id, "a1");
        assert_eq!(notebook(to.path(), &installed.id), "Boss emails first.");
        assert!(crate::chat::skills::find(to.path(), "triage-inbox").is_some());
        let again = install(to.path(), serde_json::from_str(&json).unwrap(), &[])
            .unwrap()
            .agent;
        assert_eq!(again.name, "Inbox helper (imported)");
        let mut eager: Bundle = serde_json::from_str(&json).unwrap();
        eager.agent.secrets = vec!["GITHUB_TOKEN".into()];
        eager.agent.code_network = true;
        eager.agent.can_manage_agents = true;
        eager.agent.reports_to = Some("a1".into());
        eager.agent.members = vec!["a1".into()];
        eager.agent.group_mode = "debate".into();
        let eager = install(to.path(), eager, &[]).unwrap().agent;
        assert!(eager.secrets.is_empty() && eager.reports_to.is_none());
        assert!(eager.members.is_empty() && eager.group_mode.is_empty());
        assert!(!eager.code_network && !eager.can_manage_agents);
        let mut wrong: Bundle = serde_json::from_str(&json).unwrap();
        wrong.format = "other".into();
        assert!(install(to.path(), wrong, &[]).is_err());
    }

    use super::*;

    /// The file says what the agent wants to use; the person says what it gets.
    #[test]
    fn an_imported_agent_gets_no_tool_that_is_already_here_without_being_given_it() {
        let dir = tempfile::tempdir().unwrap();
        let imported = |tools: &[&str]| {
            let mut agent = templates().remove(0);
            agent.tools = tools.iter().map(|t| (*t).to_string()).collect();
            agent.libraries = vec!["somebody's".into()];
            let bundle = Bundle {
                format: "cortex-agent".into(),
                version: 1,
                agent,
                notebook: String::new(),
                skills: Vec::new(),
                mcp_servers: Vec::new(),
            };
            install(dir.path(), bundle, &["mcp-new".into()]).unwrap()
        };
        let one = imported(&["remember", "mcp-new", "mcp-new__a", "mcp-here__b", "email"]);
        assert_eq!(one.agent.tools, ["remember", "mcp-new", "mcp-new__a"]);
        assert_eq!(one.asks, ["mcp-here__b", "email"]);
        assert!(!one.asks_all);
        assert_eq!(find(dir.path(), &one.agent.id).unwrap().tools.len(), 3);

        // An empty list would mean every tool: when all is taken out, and when the file has none.
        for tools in [&["bash", "web_search"][..], &[][..]] {
            let two = imported(tools);
            for tool in [
                "web_search",
                "browser__navigate",
                "email__send",
                "delegate",
                "search_library",
            ] {
                assert!(!allows(&two.agent, tool), "{tools:?}: {tool}");
            }
            assert!(allows(&two.agent, "update_plan"));
            assert_eq!(two.asks, tools);
            assert_eq!(two.asks_all, tools.is_empty());
        }
    }

    #[test]
    fn a_file_with_two_servers_of_one_id_is_refused() {
        let server = |command: &str| serde_json::json!({ "id": "a", "display_name": "A", "transport": "stdio", "command": command, "args": [], "env": {}, "secret_env": [] });
        let bundle = |servers| Bundle {
            format: "cortex-agent".into(),
            version: 1,
            agent: templates().remove(0),
            notebook: String::new(),
            skills: Vec::new(),
            mcp_servers: servers,
        };
        assert_eq!(servers_of(&bundle(vec![server("x")])).unwrap().len(), 1);
        assert!(servers_of(&bundle(vec![server("x"), server("y")])).is_err());
    }

    #[test]
    fn shared_agents_carry_their_tool_servers_without_secrets() {
        let mut agent = templates().remove(0);
        agent.tools = vec!["web_search".into(), "mcp-github".into()];
        agent.ask_tools = vec!["mcp-linear__create_issue".into()];
        let servers = vec![
            serde_json::json!({ "id": "github", "display_name": "GitHub", "transport": "stdio", "command": "npx", "args": ["gh-mcp"], "env": { "GITHUB_TOKEN": "ghp_secret" }, "secret_env": [] }),
            serde_json::json!({ "id": "linear", "display_name": "Linear", "transport": "http", "url": "https://mcp.linear.app/sse", "auth": { "type": "oauth" } }),
            serde_json::json!({ "id": "notion", "display_name": "Notion", "transport": "http", "url": "https://mcp.notion.com", "auth": { "type": "none" } }),
        ];
        let shared = shareable_mcp_servers(&agent, servers);
        assert_eq!(
            shared
                .iter()
                .map(|s| s["id"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["github", "linear"],
            "only the servers it uses"
        );
        assert_eq!(
            shared[0]["env"]["GITHUB_TOKEN"], "",
            "values typed into env are not shared"
        );
    }

    #[test]
    fn agents_save_and_restrict_tools() {
        let dir = tempfile::tempdir().unwrap();
        let mut agent = templates().remove(0);
        agent.id = "a1".into();
        save(dir.path(), agent.clone()).unwrap();
        assert_eq!(find(dir.path(), "a1").unwrap().name, "Researcher");
        assert!(allows(&agent, "web_search"));
        assert!(allows(&agent, "browser__navigate"));
        assert!(!allows(&agent, "bash__run"));
        assert!(!allows(&agent, "search_library"));
        agent.libraries = vec!["lib1".into()];
        assert!(
            allows(&agent, "search_library") && allows(&agent, "read_document"),
            "its libraries come with the tools that read them"
        );
        agent.tools.clear();
        assert!(allows(&agent, "bash__run"));
        assert!(save(
            dir.path(),
            Agent {
                name: " ".into(),
                ..agent.clone()
            }
        )
        .is_err());
        assert!(delete(dir.path(), "a1", false).unwrap().is_empty());
    }

    #[test]
    fn notebooks_drafts_and_teams() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(notebook(dir.path(), "a1"), "");
        save_notebook(dir.path(), "a1", "  ## Learned\n- Prefers tables  ").unwrap();
        assert_eq!(notebook(dir.path(), "a1"), "## Learned\n- Prefers tables");
        assert!(notebook_prompt("x").contains(NOTEBOOK_TOOL));
        assert!(save_notebook(dir.path(), "a1", &"x".repeat(NOTEBOOK_CHARS + 1)).is_err());
        assert!(save_notebook(dir.path(), "../evil", "x").is_err());

        let tools = ["web_search", "canvas"];
        let skills = vec!["deep-research".to_string()];
        let draft = parse_draft(
            "Sure:\n{\"name\": \"Market Watcher\", \"avatar\": \"📈\", \"description\": \"Tracks competitors\", \"instructions\": \"You watch.\", \"tools\": [\"web_search\", \"bash\"], \"skills\": [\"deep-research\", \"nope\"], \"think\": true}",
            &tools,
            &skills,
        )
        .unwrap();
        assert_eq!(
            (
                draft.name.as_str(),
                draft.tools.clone(),
                draft.skills.clone(),
                draft.think
            ),
            (
                "Market Watcher",
                vec!["web_search".to_string()],
                skills.clone(),
                true
            )
        );
        assert!(parse_draft("no json here", &tools, &skills).is_err());

        let team = templates();
        assert!(by_name(&team, "researcher").is_some());
        let prompt = team_prompt(&team, Some("researcher")).unwrap();
        assert!(prompt.contains("Writer") && !prompt.contains("**Researcher**"));
        assert!(team_prompt(&team[..1], Some("researcher")).is_none());
    }

    #[test]
    fn ask_tools_are_named_by_tool_or_connector() {
        let mut agent = templates().remove(0);
        agent.ask_tools = vec!["bash".into(), "web_search".into()];
        for (tool, asks) in [
            ("bash__run", true),
            ("web_search", true),
            ("filesystem__fs_write", false),
        ] {
            assert_eq!(asks_first(&agent, tool), asks, "{tool}");
        }
    }

    #[test]
    fn budgets_stop_an_agent() {
        let dir = tempfile::tempdir().unwrap();
        let mut agent = templates().remove(0);
        let mut c = crate::chat::store::Conversation::new(
            "11111111-1111-4111-8111-111111111111".into(),
            None,
            None,
        );
        c.agent_id = Some(agent.id.clone());
        c.usage.cost = 1.5;
        c.usage.input_tokens = 1000;
        crate::chat::store::save_conversation(dir.path(), &c).unwrap();
        let spend = spend_this_month(dir.path());
        assert_eq!(
            spend[&agent.id],
            Spend {
                runs: 1,
                tokens: 1000,
                cost: 1.5,
                unpriced_tokens: 0,
                estimated_cost: 0.0,
            }
        );
        assert!(check_budget(dir.path(), &agent).is_ok());
        agent.monthly_budget = Some(1.0);
        assert!(check_budget(dir.path(), &agent)
            .unwrap_err()
            .to_string()
            .contains("monthly budget"));
        agent.monthly_budget = Some(2.0);
        assert!(check_budget(dir.path(), &agent).is_ok());
    }

    #[test]
    fn templates_are_valid() {
        for t in templates() {
            assert!(valid_id(&t.id) && !t.name.is_empty() && !t.instructions.is_empty());
        }
    }
}
