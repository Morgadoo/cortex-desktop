//! The tools a conversation offers the model: the app's connectors, plus `ask_user`.
//!
//! A connector tool is named `{connector_id}__{tool}` as the web app named them, made safe for
//! every provider's name rules. Calls run through [`ToolRegistry::dispatch_with_transport`], so
//! connector readiness, per-tool policies and the untrusted-content gate all still apply. This
//! module adds the composer's approval mode on top: in "ask" mode every tool that can change
//! something waits for the user, and "accept edits" lets file edits through.

use crate::chat::error::ChatError;
use crate::chat::page_reads;
use serde_json::{json, Value};
use tauri::AppHandle;

pub use cortex_kernel::approval::{
    auto_check_prompt, auto_check_verdict, needs_approval, needs_approval_in, reads_only, risk,
    ApprovalMode,
};
use cortex_kernel::approval::{Effects, Level};

use crate::chat::computer::Target;

use super::approval_risk;

/// The ways a command can name the app's data folder: as it is, from `~` and from `$HOME`.
pub(in crate::chat::turn) fn protected_places(config_dir: &std::path::Path) -> Vec<String> {
    let full = config_dir.to_string_lossy().to_string();
    let mut out = vec![full.clone()];
    if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) {
        if let Ok(rest) = config_dir.strip_prefix(&home) {
            let rest = rest.to_string_lossy();
            out.push(format!("~/{rest}"));
            out.push(format!("$home/{rest}"));
            out.push(format!("${{home}}/{rest}"));
        }
    }
    out
}

/// [`risk`], and what asks in every mode beyond it ([`always_asks`]).
pub(in crate::chat::turn) fn risk_here(
    config_dir: Option<&std::path::Path>,
    tool: &ChatTool,
    input: &Value,
) -> Option<&'static str> {
    risk(tool, input).or_else(|| always_asks(config_dir, tool, input))
}

/// Why a call asks in every mode, beyond the kernel's [`risk`]: it names the app's own data
/// (where its evaluations, permissions and audit log live), which is never changed without the
/// user; or it sends a message or pays, and the user turned on "always ask" for those
/// (`settings::always_ask_to_send`, off by default).
fn always_asks(
    config_dir: Option<&std::path::Path>,
    tool: &ChatTool,
    input: &Value,
) -> Option<&'static str> {
    let dir = config_dir?;
    if cortex_kernel::approval::names_protected(tool, input, &protected_places(dir)) {
        return Some(cortex_kernel::approval::PROTECTED);
    }
    if tool.read_only || tool.connector_id.is_none() {
        return None;
    }
    let outbound = cortex_kernel::approval::sends_or_pays(&tool.tool_name)?;
    crate::settings::always_ask_to_send(dir).then(|| outbound.why())
}
pub use cortex_kernel::tool::{
    normalize_schema, safe_name, value_text, ChatTool, Outcome, ASK_USER,
};

use crate::chat::host::Host;
use crate::tools::connector_state::ToolPolicy;
use crate::tools::registry::{ApprovalDecision, CallContext, ToolDefinition, ToolRegistry};
use crate::tools::session_scope::SessionScope;

fn ask_user_tool() -> ChatTool {
    ChatTool {
        name: ASK_USER.into(),
        description: "Ask the user a short clarifying question with 2 to 5 suggested answers, \
            when the request is ambiguous and a wrong guess would waste their time. The user can \
            also type their own answer. Do not use it for questions you can answer yourself."
            .into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "question": { "type": "string", "description": "The question, in the user's language." },
                "options": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "2 to 5 short suggested answers."
                }
            },
            "required": ["question", "options"]
        }),
        connector_id: None,
        tool_name: ASK_USER.into(),
        read_only: true,
    }
}

/// The tools of every enabled, ready connector, minus disabled ones, plus the built-ins.
/// `connectors`, when given, limits the offer to those connector ids.
/// `scope` is the session's: its own folders can make the file and shell tools ready.
pub(in crate::chat::turn) fn available(
    registry: &ToolRegistry,
    connectors: Option<&[String]>,
    scope: &SessionScope,
) -> Vec<ChatTool> {
    let mut tools = vec![ask_user_tool()];
    for manifest in registry.all_manifests_in(scope) {
        if !manifest.enabled || !manifest.readiness.is_ready() {
            continue;
        }
        if connectors.is_some_and(|ids| !ids.contains(&manifest.id)) {
            continue;
        }
        for tool in manifest.tools {
            // A tool its MCP server keeps for its own interface is not the model's (MCP Apps).
            if tool.policy == ToolPolicy::Disable || !tool.offered_to_model() {
                continue;
            }
            tools.push(ChatTool {
                name: safe_name(&format!("{}__{}", manifest.id, tool.name)),
                description: tool.description.clone(),
                parameters: normalize_schema(&tool.input_schema),
                connector_id: Some(manifest.id.clone()),
                tool_name: tool.name.clone(),
                read_only: tool.read_only == Some(true),
            });
        }
    }
    // The registry's `tool_results` reader is not offered: chats take results whole and keep
    // long ones in a file of their own (`read_tool_output`).
    tools
}

/// Tools that are not registry connectors but run behind the registry's gate: the user's own
/// script tools, computer use, OpenAPI tool servers, and `feeds_read`.
fn is_external(connector_id: &str) -> bool {
    connector_id == crate::chat::tasks::feeds::CONNECTOR
        || connector_id == crate::chat::script_tools::CONNECTOR
        || connector_id == crate::chat::computer::CONNECTOR
        || connector_id.starts_with(crate::chat::openapi::PREFIX)
}

/// How the registry's gate sees an [external](is_external) tool.
fn external_definition(tool: &ChatTool, input: &Value) -> ToolDefinition {
    ToolDefinition {
        name: tool.tool_name.clone(),
        description: tool.description.clone(),
        input_schema: tool.parameters.clone(),
        read_only: Some(tool.read_only || reads_only(tool, input)),
        ..ToolDefinition::default()
    }
}

/// What the untrusted-content gate would ask about a call, for the card the approval mode shows.
fn untrusted_reason(
    host: &dyn Host,
    tool: &ChatTool,
    input: &Value,
    context: &CallContext<'_>,
    target: &Target,
) -> Option<cortex_tools::exposure::ApprovalReason> {
    let connector_id = gate_id(tool.connector_id.as_deref()?, target);
    let external = is_external(connector_id).then(|| external_definition(tool, input));
    host.registry().untrusted_reason(
        connector_id,
        &tool.tool_name,
        external.as_ref(),
        input,
        context,
    )
}

/// The connector a call meets the registry's gate as: computer use on an agent's machine is
/// [`MACHINE_GATE`](crate::chat::computer::MACHINE_GATE), whose screen is web content.
fn gate_id<'a>(connector_id: &'a str, target: &Target) -> &'a str {
    match target {
        Target::Machine { .. } if connector_id == crate::chat::computer::CONNECTOR => {
            crate::chat::computer::MACHINE_GATE
        }
        _ => connector_id,
    }
}

/// Where a call's effects land: inside the agent's machine for its `computer` calls.
fn effects_of(tool: &ChatTool, target: &Target) -> Effects {
    if tool.connector_id.as_deref() == Some(crate::chat::computer::CONNECTOR) {
        target.effects()
    } else {
        Effects::Host
    }
}

/// Why a call inside the agent's machine asks in every mode, if it does (it sends, pays or does
/// not say what it does); `None` for reads and for calls on the person's computer.
fn machine_asks(tool: &ChatTool, input: &Value, effects: Effects) -> Option<&'static str> {
    if effects != Effects::InsideMachine || reads_only(tool, input) {
        return None;
    }
    cortex_kernel::approval::machine_asks(input)
}

/// One `computer` call on `agent`'s machine: `start_machine` starts it (under the limit of two),
/// anything else runs on its screen. Never the person's screen, whatever happens.
async fn on_machine(
    host: &dyn Host,
    agent: &str,
    conversation_id: &str,
    input: &Value,
) -> Result<String, ChatError> {
    use crate::chat::machines::{image::MachineImage, lifecycle::Manager, screen};
    use crate::chat::machines::{MachineStart, MachineState, Machines};
    let config_dir = host.config_dir()?;
    let state = host.chat_state();
    let (machines, image) = (state.part::<Machines>(), state.part::<MachineImage>());
    let manager = Manager::podman(&machines, &image, &config_dir);
    if input.get("action").and_then(Value::as_str) != Some(screen::START) {
        crate::chat::machines::control::forward_to(&machines, host.app());
        let screens = state.part::<crate::chat::computer::Screens>();
        return screen::run(&manager, agent, &screens, conversation_id, input).await;
    }
    match crate::chat::agents::machine::start(&config_dir, &manager, agent, &mut |_| {}).await? {
        MachineStart::Done {
            state: MachineState::Running,
        } => Ok("The machine is running. Take a screenshot to see it.".into()),
        MachineStart::Done {
            state: MachineState::Error { message },
        } => Err(ChatError::Invalid(format!(
            "The machine did not start: {message}"
        ))),
        MachineStart::Done { state } => Err(ChatError::Invalid(format!(
            "The machine did not start (it is {state:?})."
        ))),
        MachineStart::Refused { running } => Err(ChatError::Invalid(format!(
            "Two machines already run ({}), the most at once. Tell the user, who can stop one \
             from its agent's page.",
            running.join(", ")
        ))),
    }
}

/// Whether "Always allow" in this chat answers the card (R6.11): never for a call that asks in
/// every mode; the caller also leaves out what always asks and what the Decisor raised.
fn granted_here(dir: Option<&std::path::Path>, chat: &str, tool: &ChatTool, input: &Value) -> bool {
    risk_here(dir, tool, input).is_none()
        && dir.is_some_and(|d| crate::chat::grants::allowed(d, chat, &tool.name))
}

/// "Always allow" on the card: kept for this chat until revoked, and recorded (R6.11). "Once"
/// keeps nothing.
fn grant_here(dir: Option<&std::path::Path>, chat: &str, tool: &ChatTool, said: ApprovalDecision) {
    if let (Some(dir), ApprovalDecision::Always) = (dir, said) {
        crate::chat::grants::grant(dir, chat, &tool.name, None);
    }
}

/// Runs an [external](is_external) tool through the registry's per-tool policy and
/// untrusted-content gate, then in its own way: a script in the sandbox, the screen, or an HTTP
/// call.
async fn execute_external(
    host: &dyn Host,
    tool: &ChatTool,
    input: Value,
    approved: bool,
    context: CallContext<'_>,
    target: &Target,
) -> Outcome {
    let connector_id = tool.connector_id.as_deref().unwrap_or_default();
    let conversation_id = context.conversation.unwrap_or_default();
    let definition = external_definition(tool, &input);
    let config_dir = host.config_dir().ok();
    let screens = host.chat_state().part::<crate::chat::computer::Screens>();
    // The registry takes the connector's errors as text; the work inside is typed.
    let run = |input: Value| async move {
        let result: Result<String, ChatError> = async move {
            if connector_id == crate::chat::computer::CONNECTOR {
                return match target {
                    Target::Host => {
                        crate::chat::computer::run(&screens, conversation_id, &input).await
                    }
                    Target::Machine { agent } => {
                        let done = on_machine(host, agent, conversation_id, &input).await;
                        // Every action inside the machine is in the activity log (R6.11).
                        if let Some(dir) = config_dir.as_deref() {
                            let shown = crate::chat::agents::find(dir, agent).map(|a| a.name);
                            let error = done.as_ref().err().map(ToString::to_string);
                            let who = shown.as_deref().unwrap_or(agent);
                            let error = error.as_deref();
                            crate::chat::audit::machine(dir, conversation_id, who, &input, error);
                        }
                        done
                    }
                };
            }
            let config_dir = config_dir.ok_or_else(|| {
                ChatError::Invalid("The app's data folder is not available.".into())
            })?;
            if connector_id == crate::chat::script_tools::CONNECTOR {
                let workspace = crate::chat::sandbox::workspace(&config_dir, conversation_id).ok();
                return crate::chat::script_tools::call(
                    &config_dir,
                    &tool.tool_name,
                    &input,
                    workspace.as_deref(),
                )
                .await;
            }
            if connector_id == crate::chat::tasks::feeds::CONNECTOR {
                return crate::chat::tasks::feeds::run(&config_dir, &input).await;
            }
            crate::chat::openapi::call(&config_dir, tool, &input).await
        }
        .await;
        result.map_err(String::from)
    };
    match host
        .registry()
        .dispatch_external(
            gate_id(connector_id, target),
            &definition,
            input,
            approved,
            context,
            run,
        )
        .await
    {
        Ok(Ok(text)) => Outcome {
            text,
            is_error: false,
        },
        Ok(Err(text)) => Outcome {
            text,
            is_error: true,
        },
        Err(e) => Outcome::err(e.to_ipc_string()),
    }
}

/// Runs a connector tool call. `ask_user` is the engine's, not this function's. A page the
/// `browser` connector read is recorded for `reads` (none in a temporary chat). `asked` says the
/// user approved this call on a card a moment ago (Auto's check, an agent's policy), so the
/// Decisor adds no second card for it. `target` is whose screen `computer` reaches: the
/// turn's agent's machine when it has one.
#[allow(clippy::too_many_arguments)]
pub(in crate::chat::turn) async fn execute(
    host: &dyn Host,
    tool: &ChatTool,
    input: Value,
    mode: ApprovalMode,
    asked: bool,
    conversation_id: &str,
    scope: &SessionScope,
    reads: Option<&page_reads::Session>,
    target: &Target,
) -> Outcome {
    let decisor = approval_risk::decisor(host.config_dir().ok().as_deref(), reads.is_some());
    execute_with(
        host,
        decisor,
        tool,
        input,
        mode,
        asked,
        conversation_id,
        scope,
        reads,
        false,
        target,
    )
    .await
}

/// [`execute`] for a call from a mini app or an MCP interface (`app_calls.rs`): always in Ask
/// mode, under the frame's scope. `frame_always` is [`CallContext::frame_always`].
pub(in crate::chat::turn) async fn execute_from_frame(
    host: &dyn Host,
    tool: &ChatTool,
    input: Value,
    scope: &str,
    frame_always: bool,
) -> Outcome {
    let decisor = approval_risk::decisor(host.config_dir().ok().as_deref(), false);
    execute_with(
        host,
        decisor,
        tool,
        input,
        ApprovalMode::Ask,
        false,
        scope,
        &SessionScope::global(),
        None,
        frame_always,
        &Target::Host,
    )
    .await
}

/// [`execute`] with the Decisor it asks, which a test scripts.
#[allow(clippy::too_many_arguments)]
pub(in crate::chat::turn) async fn execute_with(
    host: &dyn Host,
    decisor: std::sync::Arc<crate::chat::models::decisor::Decisor>,
    tool: &ChatTool,
    input: Value,
    mode: ApprovalMode,
    asked: bool,
    conversation_id: &str,
    scope: &SessionScope,
    reads: Option<&page_reads::Session>,
    frame_always: bool,
    target: &Target,
) -> Outcome {
    // A written tool's effect is read now, not when the turn began: access granted mid-turn
    // makes it change something from that call on.
    let fresh;
    let tool = match (tool.connector_id.as_deref(), host.config_dir()) {
        (Some(crate::chat::script_tools::CONNECTOR), Ok(dir)) => {
            match crate::chat::script_tools::load(&dir, &tool.tool_name) {
                Some(written) => {
                    fresh = ChatTool {
                        read_only: !crate::chat::script_tools::has_effects(&dir, &written),
                        ..tool.clone()
                    };
                    &fresh
                }
                None => tool,
            }
        }
        _ => tool,
    };
    let Some(connector_id) = tool.connector_id.as_deref() else {
        return Outcome::err("This tool is handled by the app.");
    };
    // Inside the agent's own machine fewer calls ask (report 07 §6.6); what sends, pays or says
    // nothing about itself asks everywhere, with its reason on the card.
    let effects = effects_of(tool, target);
    let needs_approval =
        |tool: &ChatTool, input: &Value, mode| needs_approval_in(tool, input, mode, effects);
    let in_machine = || machine_asks(tool, &input, effects);
    // A scheduled run whose task pauses for approval asks on a card instead of refusing (R6.19);
    // what is hard to undo is still refused below, as in a run allowed to make changes (R6.4).
    let pauses = mode == ApprovalMode::Unattended && pauses_for_approval(host, conversation_id);
    if let Some(text) = refused_unasked(mode, pauses) {
        if needs_approval(tool, &input, mode) {
            return Outcome::err(text);
        }
    }
    let config_dir = host.config_dir().ok();
    let always = always_asks(config_dir.as_deref(), tool, &input).or_else(in_machine);
    if mode == ApprovalMode::Autonomous || pauses {
        if let Some(why) = risk_here(config_dir.as_deref(), tool, &input).or_else(in_machine) {
            return Outcome {
                text: format!(
                    "This call was not made: {why}, and nobody is watching this scheduled run to \
                     approve it. Describe what you would have run instead."
                ),
                is_error: true,
            };
        }
    }
    // The rules' gate, then the Decisor's say, which can only make it stricter. A call the user
    // just approved has had its card.
    let base = Level::asks(always.is_some() || needs_approval(tool, &input, mode));
    let assessed = if asked {
        approval_risk::Assessed {
            level: base,
            decisor: None,
        }
    } else {
        approval_risk::assess(decisor, base, tool, &input, mode).await
    };
    let open = always.is_none() && assessed.decisor.is_none();
    let granted = open && granted_here(config_dir.as_deref(), conversation_id, tool, &input);
    let asks = assessed.level == Level::Ask && !granted;
    let mut context = CallContext {
        conversation: Some(conversation_id),
        whole: true,
        scope: Some(scope),
        frame_always,
        ..CallContext::default()
    };
    let approved = if asks {
        // The card says what the untrusted-content gate would ask, since this yes answers it.
        let shown = untrusted_reason(host, tool, &input, &context, target);
        let why = crate::chat::approval::Why {
            note: None,
            always,
            decisor: assessed.decisor,
            untrusted: shown.clone(),
            agent: None,
        };
        match host.approve_why(tool, &input, &why).await {
            ApprovalDecision::Deny => {
                return Outcome {
                    text: "The user declined this tool call. Do not retry it; ask what they \
                        would like instead."
                        .into(),
                    is_error: true,
                }
            }
            kept => grant_here(config_dir.as_deref(), conversation_id, tool, kept),
        }
        // The user said yes to this call, and to the untrusted-content gate's question as the
        // card put it. If the chat read more while the card was up, the gate asks on its own.
        context.confirmed = untrusted_reason(host, tool, &input, &context, target) == shown;
        true
    } else {
        granted || mode_approves(tool, mode)
    };
    if is_external(connector_id) {
        return execute_external(host, tool, input, approved, context, target).await;
    }
    match host
        .registry()
        .dispatch_with_transport(
            connector_id,
            &tool.tool_name,
            input,
            approved,
            false,
            false,
            context,
        )
        .await
    {
        Ok(value) => {
            let via = match (connector_id, tool.tool_name.as_str()) {
                (BROWSER, "fetch") => Some(page_reads::Via::BrowserFetch),
                (BROWSER, "navigate") => Some(page_reads::Via::BrowserNavigate),
                _ => None,
            };
            if let (Some(via), Some(session), Some(dir)) = (via, reads, config_dir.as_deref()) {
                if let Some(read) = page_read(via, &value) {
                    page_reads::record(dir, read.for_session(session));
                }
            }
            Outcome::ok(value_text(&value))
        }
        Err(e) => Outcome::err(e.to_ipc_string()),
    }
}

/// Whether the turn in `conversation` is a scheduled run that pauses for approval (R6.19).
pub(in crate::chat::turn) fn pauses_for_approval(host: &dyn Host, conversation: &str) -> bool {
    host.chat_state()
        .part::<crate::chat::scheduled_runs::ScheduledRuns>()
        .pauses(conversation)
        .is_some()
}

/// Why a call that would ask is refused where nobody can answer it: plan mode, and a scheduled
/// run that does not pause for approval. `None` where a card can ask.
fn refused_unasked(mode: ApprovalMode, pauses: bool) -> Option<&'static str> {
    match mode {
        ApprovalMode::Plan => Some(
            "Plan mode: nothing is changed yet. Do not retry; finish your investigation and \
             present this step in your plan, so the user can approve the plan and switch modes.",
        ),
        ApprovalMode::Unattended if !pauses => Some(
            "This scheduled run may not make changes, so the call was not made. Describe what \
             you would have done instead; the user can allow changes for this task.",
        ),
        _ => None,
    }
}

/// Whether the approval mode itself lets a call run without asking, which settles the registry's
/// per-tool policy (`Ask` for any tool that declares none): Auto and Full auto for every call,
/// "Edits on its own" for file changes. Without it, that mode still asked before every edit.
fn mode_approves(tool: &ChatTool, mode: ApprovalMode) -> bool {
    match mode {
        ApprovalMode::Autonomous | ApprovalMode::Auto => true,
        ApprovalMode::AcceptEdits => tool.connector_id.as_deref() == Some("filesystem"),
        ApprovalMode::Ask | ApprovalMode::Plan | ApprovalMode::Unattended => false,
    }
}

/// The connector that fetches web pages for the model.
const BROWSER: &str = "browser";

/// The page-read entry for what a page-reading tool returned (`browser` fetch or navigate, or
/// `browser_view`): its `url`, `final_url`, `status`, `content_type`, `bytes` and `title` when
/// present, and the hash of the text the model got (`content`, or `text`). `None` without a `url`.
pub(in crate::chat::turn) fn page_read(
    via: page_reads::Via,
    value: &Value,
) -> Option<page_reads::PageRead> {
    let url = value.get("url").and_then(Value::as_str)?;
    let text = match value.get("content").or_else(|| value.get("text")) {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    };
    let field = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    Some(page_reads::PageRead {
        status: value
            .get("status")
            .and_then(Value::as_u64)
            .and_then(|s| u16::try_from(s).ok()),
        title: field("title"),
        content_type: field("content_type"),
        bytes: value.get("bytes").and_then(Value::as_u64),
        ..page_reads::PageRead::new(via, url, &text).final_url(&field("final_url"))
    })
}

/// The connectors set up, as the library sync takes them.
pub(crate) fn registry_connectors(
    app: &AppHandle,
) -> Vec<std::sync::Arc<dyn crate::tools::registry::Connector>> {
    tauri::Manager::state::<crate::tools::registry::ToolRegistry>(app)
        .connectors()
        .into_iter()
        .map(|c| c as std::sync::Arc<dyn crate::tools::registry::Connector>)
        .collect()
}

#[cfg(test)]
mod machine_tests;
#[cfg(test)]
mod paused_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(connector: Option<&str>, read_only: bool) -> ChatTool {
        ChatTool {
            name: "x".into(),
            description: String::new(),
            parameters: json!({}),
            connector_id: connector.map(Into::into),
            tool_name: "x".into(),
            read_only,
        }
    }

    #[test]
    fn names_are_made_safe_for_providers() {
        assert_eq!(
            safe_name("mcp-github__search.code"),
            "mcp-github__search_code"
        );
        assert_eq!(safe_name(&"a".repeat(80)).len(), 64);
    }

    #[test]
    fn schemas_become_objects_with_properties() {
        let schema = normalize_schema(&json!({"$schema": "x"}));
        assert_eq!(schema, json!({"type": "object", "properties": {}}));
        let kept = normalize_schema(&json!({"type": "object", "properties": {"a": {}}}));
        assert_eq!(kept["properties"], json!({"a": {}}));
    }

    #[test]
    fn approval_follows_the_mode() {
        let none = json!({});
        let write = tool(Some("filesystem"), false);
        let shell = tool(Some("bash"), false);
        let read = tool(Some("filesystem"), true);
        assert!(needs_approval(&write, &none, ApprovalMode::Ask));
        // Auto's check: clear yes, a reason to ask, and unclear answers ask.
        assert_eq!(auto_check_verdict("ALLOW"), None);
        assert_eq!(auto_check_verdict("allow - fine"), None);
        assert_eq!(
            auto_check_verdict("ASK: it emails your whole team.").as_deref(),
            Some("it emails your whole team")
        );
        assert!(auto_check_verdict("Hmm, not sure").is_some());
        assert!(auto_check_prompt(
            "fix the typo",
            "filesystem__fs_write",
            &json!({"path": "a.md"})
        )
        .contains("fix the typo"));
        // Smart-approve: risky calls ask even in full auto.
        let rm = json!({"command": "cd build &&  rm   -rf  ./out"});
        assert_eq!(risk(&shell, &rm), Some("it deletes files recursively"));
        assert!(needs_approval(&shell, &rm, ApprovalMode::Auto));
        assert!(needs_approval(
            &shell,
            &json!({"args": ["git", "push --force"]}),
            ApprovalMode::AcceptEdits
        ));
        assert!(risk(&shell, &json!({"command": "ls -la && cargo test"})).is_none());
        assert!(!needs_approval(
            &shell,
            &json!({"command": "ls"}),
            ApprovalMode::Auto
        ));
        assert!(
            needs_approval(&write, &none, ApprovalMode::Plan),
            "plan mode refuses what would ask"
        );
        assert!(
            !needs_approval(&write, &none, ApprovalMode::Auto),
            "full auto asks for nothing"
        );
        assert!(!needs_approval(&write, &none, ApprovalMode::AcceptEdits));
        assert!(needs_approval(&shell, &none, ApprovalMode::AcceptEdits));
        assert!(!needs_approval(&read, &none, ApprovalMode::Ask));
        assert!(!needs_approval(&ask_user_tool(), &none, ApprovalMode::Ask));
    }

    #[test]
    fn edits_on_its_own_changes_files_without_the_registry_asking() {
        let write = tool(Some("filesystem"), false);
        let shell = tool(Some("bash"), false);
        assert!(mode_approves(&write, ApprovalMode::AcceptEdits));
        assert!(!mode_approves(&shell, ApprovalMode::AcceptEdits));
        assert!(mode_approves(&shell, ApprovalMode::Auto));
        assert!(mode_approves(&shell, ApprovalMode::Autonomous));
        for mode in [
            ApprovalMode::Ask,
            ApprovalMode::Plan,
            ApprovalMode::Unattended,
        ] {
            assert!(!mode_approves(&write, mode));
        }
    }

    #[test]
    fn reading_the_web_needs_no_approval_but_posting_does() {
        let mut fetch = tool(Some("browser"), false);
        fetch.tool_name = "fetch".into();
        assert!(!needs_approval(
            &fetch,
            &json!({"url": "https://x"}),
            ApprovalMode::Ask
        ));
        assert!(!needs_approval(
            &fetch,
            &json!({"method": "get"}),
            ApprovalMode::Ask
        ));
        assert!(needs_approval(
            &fetch,
            &json!({"method": "POST"}),
            ApprovalMode::Ask
        ));
        let mut navigate = tool(Some("browser"), false);
        navigate.tool_name = "navigate".into();
        assert!(!needs_approval(&navigate, &json!({}), ApprovalMode::Ask));
    }

    #[test]
    fn the_registry_offers_ask_user_even_without_connectors() {
        let registry = ToolRegistry::new();
        let tools = available(&registry, None, &SessionScope::global());
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, ASK_USER);
        assert!(tools[0].definition().is_some());
    }

    #[test]
    fn a_tool_kept_for_its_server_s_interface_is_not_offered() {
        use crate::tools::registry::testing::FakeConnector;
        use crate::tools::registry::ToolUi;
        let registry = ToolRegistry::new();
        let app_only = ToolUi {
            resource_uri: None,
            model: false,
            app: true,
        };
        let shown = ToolUi {
            resource_uri: Some("ui://news/panel".into()),
            model: true,
            app: true,
        };
        registry.register(
            FakeConnector::new("mcp-news")
                .listing(&["refresh", "headlines"])
                .with_ui("refresh", app_only, "")
                .with_ui("headlines", shown, "<p>"),
        );
        let names: Vec<String> = available(&registry, None, &SessionScope::global())
            .into_iter()
            .map(|t| t.name)
            .collect();
        assert!(
            names.contains(&"mcp-news__headlines".to_string()),
            "{names:?}"
        );
        assert!(
            !names.contains(&"mcp-news__refresh".to_string()),
            "{names:?}"
        );
    }

    #[tokio::test]
    async fn an_interface_is_read_only_from_an_enabled_connector() {
        use crate::tools::registry::testing::FakeConnector;
        use crate::tools::registry::ToolUi;
        let registry = ToolRegistry::new();
        let shown = ToolUi {
            resource_uri: Some("ui://news/panel".into()),
            model: true,
            app: true,
        };
        registry.register(
            FakeConnector::new("mcp-news")
                .listing(&["headlines"])
                .with_ui("headlines", shown, "<p>news</p>"),
        );
        assert_eq!(
            registry
                .ui_resource("mcp-news", "ui://news/panel")
                .await
                .unwrap(),
            "<p>news</p>"
        );
        assert!(registry
            .ui_resource("mcp-other", "ui://news/panel")
            .await
            .is_err());
        registry.set_connector_enabled("mcp-news", false);
        assert!(registry
            .ui_resource("mcp-news", "ui://news/panel")
            .await
            .is_err());
    }

    #[test]
    fn a_command_naming_the_app_s_data_always_asks() {
        let shell = tool(Some("bash"), false);
        let dir = std::path::Path::new("/data/cortex");
        let write = json!({ "command": "echo '{}' > /data/cortex/evals/trips/cases/a.json" });
        assert_eq!(
            risk_here(Some(dir), &shell, &write),
            Some(cortex_kernel::approval::PROTECTED)
        );
        assert!(risk_here(Some(dir), &shell, &json!({ "command": "cargo test" })).is_none());
        assert!(risk_here(None, &shell, &write).is_none());
    }
}
