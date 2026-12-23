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
use cortex_kernel::approval::{code_auto::Decision, Effects, Level};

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
use crate::tools::connectors::bash::Place;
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
    mode: ApprovalMode,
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
                        let nobody = mode.unattended();
                        let done = on_machine(host, agent, conversation_id, &input, nobody).await;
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
    notes: &code_auto::Notes,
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
        notes,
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
    mut input: Value,
    scope: &str,
    frame_always: bool,
) -> Outcome {
    if let Some(arguments) = input.as_object_mut() {
        keep_offered(tool, arguments);
    }
    let decisor = approval_risk::decisor(host.config_dir().ok().as_deref(), false);
    execute_with(
        &Default::default(),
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
    notes: &code_auto::Notes,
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
    if matches!(target, Target::Machine { .. })
        && matches!(tool.connector_id.as_deref(), Some("browser" | "filesystem"))
    {
        return Outcome::err(crate::chat::machines::HOST_TOOLS_UNAVAILABLE);
    }
    let fresh = with_fresh_effects(host, tool);
    let tool: &ChatTool = &fresh;
    let Some(connector_id) = tool.connector_id.as_deref() else {
        return Outcome::err("This tool is handled by the app.");
    };
    // Inside the agent's own machine fewer calls ask (report 07 §6.6); what sends, pays or says
    // nothing about itself asks everywhere, with its reason on the card.
    let effects = effects_of(tool, target);
    let needs_approval =
        |tool: &ChatTool, input: &Value, mode| needs_approval_in(tool, input, mode, effects);
    let in_machine = || machine_asks(tool, &input, effects);
    let config_dir = host.config_dir().ok();
    let dir = config_dir.as_deref();
    // Where a command will run; it is then held to that ([`task_commands::isolated_only`]).
    let placed = Placed::of(tool, &input, scope, dir).await;
    let (place, sandboxed, reading) = (placed.place, placed.sandboxed, placed.reading);
    // A scheduled run whose task pauses for approval asks on a card instead of refusing (R6.19);
    // what is hard to undo is still refused below, as in a run allowed to make changes (R6.4).
    let waits = mode.unattended() && pauses_for_approval(host, conversation_id);
    let pauses = waits && mode == ApprovalMode::Unattended;
    if let Some(text) = refused_unasked(mode, pauses) {
        if !reading && needs_approval(tool, &input, mode) {
            return Outcome::err(text);
        }
    }
    let always = always_asks(dir, tool, &input).or_else(in_machine);
    if mode == ApprovalMode::Autonomous || pauses {
        if let Some(why) = risk_here(dir, tool, &input).or_else(in_machine) {
            return nobody_watches(why);
        }
    }
    let Rules {
        code,
        always,
        outside,
        ruled,
    } = match folder_rules(
        notes,
        host,
        decisor.clone(),
        tool,
        &input,
        mode,
        asked,
        conversation_id,
        scope,
        always,
        placed,
    )
    .await
    {
        Ok(rules) => rules,
        Err(blocked) => return blocked,
    };
    // On this computer Automatic and a routine ask, until the person lets this chat work there.
    let on_computer = task_commands::on_computer(mode, place, tool, &input, scope);
    let alone = matches!(mode, ApprovalMode::Auto | ApprovalMode::Autonomous) && !asked;
    let base = Level::asks(
        always.is_some()
            || outside.is_some()
            || (alone && on_computer.is_some())
            || (code.is_none() && needs_approval(tool, &input, mode)),
    );
    let assessed = if asked || code.is_some() || (mode == ApprovalMode::Auto && sandboxed) {
        approval_risk::Assessed {
            level: base,
            decisor: None,
        }
    } else {
        approval_risk::assess(decisor, base, tool, &input, mode).await
    };
    let open = always.is_none() && assessed.decisor.is_none() && !(ruled && outside.is_some());
    let key = task_commands::grant_key(tool, scope, place);
    // No grant covers what is hard to undo; in a Code folder in Automatic, `code` has said it.
    let safe = code.is_some() || risk_here(dir, tool, &input).is_none();
    let granted =
        open && (reading || (safe && task_commands::granted(dir, conversation_id, key, tool)));
    let once_only = ruled && (always.is_some() || outside.is_some());
    let asks = assessed.level == Level::Ask && !granted && !(asked && code.is_some());
    if let Some(why) = outside
        .or(on_computer)
        .filter(|_| asks && mode == ApprovalMode::Autonomous && !waits)
    {
        return nobody_watches(why);
    }
    let mut context = CallContext {
        conversation: Some(conversation_id),
        whole: true,
        scope: Some(scope),
        frame_always,
        ..CallContext::default()
    };
    let approved =
        if asks {
            // The card says what the untrusted-content gate would ask, since this yes answers it.
            let shown = untrusted_reason(host, tool, &input, &context, target);
            let why = crate::chat::approval::Why {
                note: None,
                always: always.or(outside).or(on_computer),
                computer: place == Some(Place::Computer),
                decisor: assessed.decisor,
                untrusted: shown.clone(),
                task: sandboxed && code.is_none(),
                once_only,
                ..Default::default()
            };
            match host.approve_why(tool, &input, &why).await {
                ApprovalDecision::Deny => return Outcome::err(
                    "The user declined this tool call. Do not retry it; ask what they would like \
                     instead.",
                ),
                _ if once_only => (),
                kept => grant_here(dir, conversation_id, key, kept),
            }
            // The user said yes to this call, and to the untrusted-content gate's question as the
            // card put it. If the chat read more while the card was up, the gate asks on its own.
            context.confirmed = untrusted_reason(host, tool, &input, &context, target) == shown;
            true
        } else {
            context.confirmed = code == Some(Decision::Run)
                || task_commands::sends_nothing(sandboxed, tool, &input, mode, scope);
            granted || mode_approves(tool, mode)
        };
    let input = task_commands::isolated_only(place, host.registry(), tool, scope, input);
    if is_external(connector_id) {
        return execute_external(host, tool, input, approved, context, target, mode).await;
    }
    dispatch_connector(host, tool, input, approved, context, reads, dir).await
}

/// Where a call's command runs, when it is one, and whether it only reads there.
#[derive(Clone, Copy)]
struct Placed {
    place: Option<Place>,
    sandboxed: bool,
    reading: bool,
}

impl Placed {
    async fn of(
        tool: &ChatTool,
        input: &Value,
        scope: &SessionScope,
        dir: Option<&std::path::Path>,
    ) -> Self {
        let place = task_commands::place(tool, input, scope, dir).await;
        let sandboxed = place == Some(Place::Isolated);
        Self {
            place,
            sandboxed,
            reading: task_commands::reads_only(tool, input, sandboxed),
        }
    }
}

/// What the rules of the chat's folder say about a call.
struct Rules {
    /// Automatic's own decision in a Code folder.
    code: Option<Decision>,
    /// Why it asks in every mode.
    always: Option<&'static str>,
    /// Why it asks here: it leaves the folder, or what isolates it.
    outside: Option<&'static str>,
    /// `outside` is one of the folder's rules, which no yes for the chat covers.
    ruled: bool,
}

/// The folder's rules for a call, or why the review of Automatic stopped it.
#[allow(clippy::too_many_arguments)]
async fn folder_rules(
    notes: &code_auto::Notes,
    host: &dyn Host,
    decisor: std::sync::Arc<crate::chat::models::decisor::Decisor>,
    tool: &ChatTool,
    input: &Value,
    mode: ApprovalMode,
    asked: bool,
    conversation_id: &str,
    scope: &SessionScope,
    always: Option<&'static str>,
    placed: Placed,
) -> Result<Rules, Outcome> {
    let config_dir = host.config_dir().ok();
    let dir = config_dir.as_deref();
    let Placed {
        place,
        sandboxed,
        reading,
    } = placed;
    let code = dir
        .filter(|d| code_auto::enabled(mode, scope, d))
        .and_then(|d| code_auto::decision(scope, d, conversation_id, tool, input, sandboxed));
    let always = always.filter(|why| {
        code.is_none()
            || *why != cortex_kernel::approval::PROTECTED
            || dir.is_none_or(|d| code_auto::names_protected(d, conversation_id, tool, input))
    });
    let outside = match code {
        Some(Decision::Ask(reason)) => Some(reason),
        Some(Decision::Review) if !asked && always.is_none() => {
            code_auto::review(notes, host, decisor, conversation_id, tool, input).await?;
            None
        }
        None if !asked => task_commands::automatic_asks(mode, tool, input, scope, sandboxed).await,
        _ => None,
    };
    // What a yes for the chat never covers, in the modes where `code` does not say it.
    let held = dir
        .filter(|_| code.is_none() && !asked && !reading && !sandboxed && place.is_some())
        .and_then(|d| code_auto::never_kept(scope, d, conversation_id, tool, input));
    Ok(Rules {
        code,
        always,
        outside: held.or(outside),
        ruled: code.is_some() || held.is_some(),
    })
}

/// What a scheduled run is told of a call that would ask, when nobody is there to answer.
fn nobody_watches(why: &str) -> Outcome {
    Outcome::err(format!(
        "This call was not made: {why}, and nobody is watching this scheduled run to approve it. \
         Describe what you would have run instead."
    ))
}

async fn dispatch_connector(
    host: &dyn Host,
    tool: &ChatTool,
    input: Value,
    approved: bool,
    context: CallContext<'_>,
    reads: Option<&page_reads::Session>,
    dir: Option<&std::path::Path>,
) -> Outcome {
    let connector_id = tool.connector_id.as_deref().unwrap_or_default();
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
            if let (Some(via), Some(session), Some(dir)) = (via, reads, dir) {
                if let Some(read) = page_read(via, &value) {
                    page_reads::record(dir, read.for_session(session));
                }
            }
            Outcome::ok(value_text(&value))
        }
        Err(e) => Outcome::err(e.to_ipc_string()),
    }
}

/// `tool` with a written tool's effect read now, not when the turn began: access granted
/// mid-turn makes it change something from that call on.
fn with_fresh_effects<'a>(host: &dyn Host, tool: &'a ChatTool) -> std::borrow::Cow<'a, ChatTool> {
    use crate::chat::script_tools;
    if let (Some(script_tools::CONNECTOR), Ok(dir)) =
        (tool.connector_id.as_deref(), host.config_dir())
    {
        if let Some(written) = script_tools::load(&dir, &tool.tool_name) {
            return std::borrow::Cow::Owned(ChatTool {
                read_only: !script_tools::has_effects(&dir, &written),
                ..tool.clone()
            });
        }
    }
    std::borrow::Cow::Borrowed(tool)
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

mod arguments;
pub(in crate::chat::turn) mod code_auto;
mod on_machine;
mod task_commands;
use arguments::keep_offered;
pub(in crate::chat::turn) use arguments::keep_offered_in;
use on_machine::on_machine;
use task_commands::grant_here;
pub(in crate::chat::turn) use task_commands::{
    asks_for_computer, from_run_code, grant_key, in_task, place, AGENT_GRANT, GRANT as TASK_GRANT,
};

#[cfg(test)]
mod isolation_tests;
#[cfg(test)]
mod machine_tests;
#[cfg(test)]
mod paused_tests;

#[cfg(test)]
mod read_only_tests;
#[cfg(test)]
mod task_tests;
#[cfg(test)]
mod tests;
