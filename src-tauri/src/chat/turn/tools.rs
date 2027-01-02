//! The tools a conversation offers the model: the app's connectors, plus `ask_user`.
//!
//! A connector tool is named `{connector_id}__{tool}` as the web app named them, made safe for
//! every provider's name rules. Calls run through [`ToolRegistry::dispatch_with_transport`], so
//! connector readiness, per-tool policies and the untrusted-content gate all still apply. This
//! module adds the composer's approval mode on top: in "ask" mode every tool that can change
//! something waits for the user, and "accept edits" lets file edits through.

use crate::chat::error::ChatError;
use crate::chat::page_reads;
use crate::tools::error::ToolError;
use serde_json::{json, Value};
use tauri::AppHandle;

pub(in crate::chat::turn) use cortex_kernel::approval::decide::Place;
use cortex_kernel::approval::decide::{Effect, Mode, Presence};
pub use cortex_kernel::approval::{
    auto_check_prompt, auto_check_verdict, reads_only, ApprovalMode,
};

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

pub use cortex_kernel::tool::{
    normalize_schema, safe_name, value_text, ChatTool, Outcome, ASK_USER,
};

use crate::chat::host::Host;
use crate::tools::connector_state::ToolPolicy;
use crate::tools::registry::{CallContext, ToolDefinition, ToolRegistry};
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
) -> Result<Outcome, ToolError> {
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
            let off = host.chat_state().part::<crate::chat::openapi::Off>();
            crate::chat::openapi::call(&config_dir, &off, tool, &input).await
        }
        .await;
        result.map_err(String::from)
    };
    let ran = host
        .registry()
        .dispatch_external(
            gate_id(connector_id, target),
            &definition,
            input,
            approved,
            context,
            run,
        )
        .await?;
    let is_error = ran.is_err();
    Ok(Outcome {
        text: ran.unwrap_or_else(|text| text),
        is_error,
    })
}

/// Runs a connector tool call within `turn`'s scope, once the gate lets it ([`admit`]).
/// `ask_user` is the engine's, not this function's. A page the `browser` connector read is
/// recorded for `reads` (none in a temporary chat).
pub(in crate::chat::turn) async fn execute(
    call: &Call<'_>,
    turn: &SessionScope,
    opinions: Opinions<'_>,
    reads: Option<&page_reads::Session>,
    frame_always: bool,
) -> Outcome {
    let connector_id = call.tool.connector_id.as_deref();
    if matches!(call.target, Target::Machine { .. })
        && matches!(connector_id, Some("browser" | "filesystem"))
    {
        return Outcome::err(crate::chat::machines::HOST_TOOLS_UNAVAILABLE);
    }
    let Some(connector_id) = connector_id else {
        return Outcome::err("This tool is handled by the app.");
    };
    // Before anything else is read of the tool: what changes after this is not what is let through.
    let pin = (call.pin.map(str::to_string)).or_else(|| facts::pin(call));
    let fresh = with_fresh_effects(call.host, call.tool);
    let call = &Call {
        tool: &fresh,
        pin: pin.as_deref(),
        ..*call
    };
    let (host, tool) = (call.host, call.tool);
    let untrusted = |scope: &SessionScope| {
        let context = CallContext {
            conversation: Some(call.chat),
            whole: true,
            scope: Some(scope),
            frame_always,
            ..CallContext::default()
        };
        untrusted_reason(host, tool, call.input, &context, call.target)
    };
    let admitted = match admit(call, turn, Some(opinions), &untrusted, None).await {
        Ok(admitted) => admitted,
        Err(told) => return told,
    };
    let place = match call.target {
        Target::Machine { agent } if connector_id == crate::chat::computer::CONNECTOR => {
            Some(crate::chat::grants::machine(agent))
        }
        _ => page_place(call.input).filter(|_| connector_id == "browser"),
    };
    let context = CallContext {
        conversation: Some(call.chat),
        whole: true,
        scope: Some(&admitted.scope),
        frame_always,
        confirmed: admitted.confirmed,
        place: place.as_deref(),
        pin: pin.as_deref(),
        nobody: admitted.facts.presence == Presence::Nobody,
        confidential: call.confidential,
        ..CallContext::default()
    };
    // One that the person set to ask was asked about above. The registry's per-tool policy still
    // asks about a reading tool that declares it, where the approval mode asks for changes.
    let reads_only = admitted.facts.effect == Effect::Read && connector_id != "bash";
    let approved = admitted.asked || !reads_only || admitted.facts.mode == Mode::Auto;
    // What was decided as isolated runs isolated or not at all.
    let isolated = admitted.facts.place != Place::Host;
    let input = task_commands::isolated_only(
        isolated && connector_id == "bash",
        host.registry(),
        tool,
        &admitted.scope,
        call.input.clone(),
    );
    let gated = untrusted(&admitted.scope).filter(|_| !admitted.confirmed);
    let running = async {
        if is_external(connector_id) {
            execute_external(host, tool, input, approved, context, call.target, call.mode).await
        } else {
            dispatch_connector(host, tool, input, approved, context, reads, Some(call.dir)).await
        }
    };
    let added = crate::tools::connectors::bash::added_folder(&admitted.scope);
    let done = match added.filter(|_| connector_id == "bash") {
        // Letting go of the command stops it, as Stop does.
        Some(folder) => tokio::select! {
            biased;
            done = running => done,
            () = taken_back(call, folder) => return Outcome::err(
                "The command was stopped: the user made the folder read only. What it changed \
                 until then stays.",
            ),
        },
        None => running.await,
    };
    done.unwrap_or_else(|e| match e {
        ToolError::ApprovalDenied if gated.is_some() => {
            admit::declined_after_reading(call, gated.as_ref())
        }
        ToolError::ApprovalDenied if context.nobody => admit::set_to_ask(call),
        e => told(e),
    })
}

/// What the model is told of a call that the registry refused. The window shows the person only the
/// error's own words about a connection that is off (`run-output.ts`).
fn told(error: ToolError) -> Outcome {
    cortex_tools::progress::fails(error.group());
    let off = matches!(error, ToolError::ConnectorDisabled);
    let then = off.then_some(" Only the user can do that: say so, and do not retry it.");
    Outcome::err(error.to_ipc_string() + then.unwrap_or_default())
}

/// Waits until the chat may no longer change `folder`.
async fn taken_back(call: &Call<'_>, folder: &std::path::Path) {
    use crate::chat::{grants, store};
    let chat = store::owner_chat(call.chat);
    let held = || {
        let mut kept = grants::list(call.dir).into_iter();
        kept.any(|g| g.conversation == chat && g.is_for(folder))
    };
    while held() {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
}

/// [`execute`] for a call from a mini app or an MCP interface (`app_calls.rs`): always in Ask
/// mode, under the frame's scope. `frame_always` is [`CallContext::frame_always`]. `pin`: what the
/// person allowed a mini app to use the tool as.
pub(in crate::chat::turn) async fn execute_from_frame(
    host: &dyn Host,
    tool: &ChatTool,
    mut input: Value,
    scope: &str,
    frame_always: bool,
    pin: Option<&str>,
) -> Outcome {
    if let Some(arguments) = input.as_object_mut() {
        keep_offered(tool, arguments);
    }
    let dir = match host.config_dir() {
        Ok(dir) => dir,
        Err(e) => return Outcome::err(e.to_string()),
    };
    let call = Call {
        host,
        dir: &dir,
        chat: scope,
        tool,
        input: &input,
        mode: ApprovalMode::Ask,
        target: &Target::Host,
        restore_point: false,
        unsaved: None,
        repository: false,
        isolated: false,
        quiet: false,
        confidential: false,
        pin,
    };
    let opinions = Opinions {
        notes: &Default::default(),
        decisor: approval_risk::decisor(Some(&dir), false),
        review: None,
    };
    execute(&call, &SessionScope::global(), opinions, None, frame_always).await
}

async fn dispatch_connector(
    host: &dyn Host,
    tool: &ChatTool,
    input: Value,
    approved: bool,
    context: CallContext<'_>,
    reads: Option<&page_reads::Session>,
    dir: Option<&std::path::Path>,
) -> Result<Outcome, ToolError> {
    let connector_id = tool.connector_id.as_deref().unwrap_or_default();
    let value = host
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
        .await?;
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
    Ok(Outcome::ok(value_text(&value)))
}

/// `tool` with a written tool's effect read now, not when the turn began: access granted
/// mid-turn makes it change something from that call on. So does what an MCP server says of a tool
/// that only read when the turn began.
fn with_fresh_effects<'a>(host: &dyn Host, tool: &'a ChatTool) -> std::borrow::Cow<'a, ChatTool> {
    use crate::chat::script_tools;
    let connector = tool.connector_id.as_deref().unwrap_or_default();
    if tool.read_only && connector.starts_with("mcp-") {
        let now = host.registry().tool(connector, &tool.tool_name);
        return std::borrow::Cow::Owned(ChatTool {
            read_only: now.is_some_and(|now| now.read_only == Some(true)),
            ..tool.clone()
        });
    }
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

mod admit;
mod arguments;
pub(in crate::chat::turn) mod code_auto;
pub(in crate::chat::turn) mod facts;
mod on_machine;
mod pushes;
mod saved;
mod task_commands;
pub(in crate::chat::turn) use admit::{admit, may_ask, Admitted, Card, Opinions};
use arguments::keep_offered;
pub(in crate::chat::turn) use arguments::keep_offered_in;
pub(in crate::chat) use facts::went_outside;
pub(in crate::chat::turn) use facts::{only_reads, page_of, page_place, sites_open, Call};
use on_machine::on_machine;
#[cfg(test)]
pub(in crate::chat::turn) use task_commands::GRANT as TASK_GRANT;
pub(in crate::chat::turn) use task_commands::{code_runs_in_folder, from_run_code, in_task};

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
pub(in crate::chat::turn) mod test_calls;
#[cfg(test)]
mod tests;
