//! Another app's request to a model, by the rules of a message in a chat: the personal-data
//! filter, the agent's monthly budget, the activity log and the trace its cost is counted from.
//! Every endpoint, and `ask` of the MCP server, asks through here.

use super::*;
use crate::chat::{agents, connect, context, pricing, privacy, traces};
use futures::StreamExt as _;
use rig_core::completion::Usage;
use rig_core::operation::Completion;
use rig_core::streaming::{Item, StreamEvent, Streamed};
use rig_core::DynModel;

/// Said when an agent has a budget and what this request costs could not be counted in it.
const UNCOUNTED: &str = "Not sent: this agent has a monthly budget, and Cortex could not record what this request costs.";

/// Why a request was not sent.
#[derive(Debug)]
pub(super) enum Refused {
    /// The agent's budget for the month is spent: another model id would not help.
    Budget(String),
    Model(String),
}

impl Refused {
    /// What to answer with: `otherwise` and its `hint` when the model id may be the trouble.
    pub(super) fn said(self, otherwise: StatusCode, hint: &str) -> (StatusCode, String) {
        match self {
            Refused::Budget(why) => (StatusCode::PAYMENT_REQUIRED, why),
            Refused::Model(why) => (otherwise, format!("{why} {hint}")),
        }
    }

    pub(super) fn message(self) -> String {
        match self {
            Refused::Budget(why) | Refused::Model(why) => why,
        }
    }
}

impl From<&str> for Refused {
    fn from(why: &str) -> Self {
        Refused::Model(why.into())
    }
}

impl From<crate::chat::error::ChatError> for Refused {
    fn from(e: crate::chat::error::ChatError) -> Self {
        Refused::Model(e.to_string())
    }
}

/// An agent's own preamble: who it is, its instructions and its notebook.
fn preamble(config_dir: &Path, agent: &agents::Agent) -> String {
    let mut preamble = format!("You are {}", agent.name);
    if !agent.description.trim().is_empty() {
        preamble.push_str(&format!(": {}", agent.description.trim()));
    }
    preamble.push_str(".\n\n");
    preamble.push_str(agent.instructions.trim());
    let notebook = agents::notebook(config_dir, &agent.id);
    if !notebook.trim().is_empty() {
        preamble.push_str("\n\n");
        preamble.push_str(&agents::notebook_prompt(&notebook));
    }
    preamble
}

/// Puts an agent's preamble ahead of the caller's own system text.
pub(super) fn with_agent(request: CompletionRequest, agent: Option<String>) -> CompletionRequest {
    match agent {
        None => request,
        Some(agent) => {
            let own = request
                .system_instructions()
                .map(str::to_string)
                .filter(|p| !p.trim().is_empty());
            request.preamble(match own {
                Some(own) => format!("{agent}\n\n{own}"),
                None => agent,
            })
        }
    }
}

/// A request about to leave, recorded as sent.
pub(super) struct Asking {
    model: DynModel<Completion>,
    request: CompletionRequest,
    record: Record,
}

/// What a request that was answered without streaming gives back.
pub(super) struct Answer {
    pub text: String,
    pub input: u64,
    pub output: u64,
}

impl Asking {
    /// `request` for the model id another app gave: a model, a profile, or an agent.
    pub(super) async fn begin(
        config_dir: &Path,
        model: &str,
        request: CompletionRequest,
    ) -> Result<Self, Refused> {
        let agent = match model.strip_prefix(AGENT_PREFIX) {
            Some(id) => {
                Some(agents::find(config_dir, id).ok_or("There is no agent with that id.")?)
            }
            None => None,
        };
        let wanted = match &agent {
            None => model.to_string(),
            Some(agent) => agent
                .model
                .clone()
                .or_else(|| crate::chat::providers::load(config_dir).default_model)
                .ok_or("The agent has no model and there is no default model.")?,
        };
        if let Some(agent) = &agent {
            agents::check_budget(config_dir, agent).map_err(|e| Refused::Budget(e.to_string()))?;
        }
        // Another app's request: with Privado on it runs here or not at all (R5.8).
        let reference = connect::errand(config_dir, &wanted).await?;
        let filtered = privacy::applies(config_dir, &reference, None);
        let model = crate::chat::engine::connect_model(config_dir, &reference).await?;
        let mut request = with_agent(request, agent.as_ref().map(|a| preamble(config_dir, a)));
        let redactions = privacy::filter(config_dir, &reference, &mut request, filtered);
        let run = uuid::Uuid::new_v4().to_string();
        let limited = (agent.as_ref()).is_some_and(|a| a.monthly_budget.is_some_and(|b| b > 0.0));
        let agent = agent.as_ref().map(|a| a.id.as_str());
        // Its trace is all that a request in no chat is counted by.
        if !traces::start_run(config_dir, &run, "", agent, &reference) && limited {
            return Err(Refused::Budget(UNCOUNTED.into()));
        }
        crate::chat::audit::from(crate::chat::audit::OTHER_APP, "", Some(&run), async {
            connect::record_egress(
                config_dir,
                "errand",
                "",
                Some(&run),
                &reference,
                &request,
                Vec::new(),
            );
        })
        .await;
        Ok(Self {
            model,
            record: Record {
                config_dir: config_dir.to_path_buf(),
                run,
                reference,
                started: std::time::Instant::now(),
                sent: context::request_tokens(&request),
                arrived: 0,
                first_ms: None,
                redactions,
                closed: false,
            },
            request,
        })
    }

    /// The whole answer.
    pub(super) async fn answer(mut self) -> Result<Answer, String> {
        match self.model.call(self.request).await {
            Ok(mut response) => {
                self.record.close(Some(&mut response.usage), "done");
                Ok(Answer {
                    text: self.record.redactions.restore(&response.text()),
                    input: response.usage.input_tokens.unwrap_or(0),
                    output: response.usage.output_tokens.unwrap_or(0),
                })
            }
            Err(e) => {
                self.record.close(None, "error");
                Err(crate::chat::egress::rig_reason(&e))
            }
        }
    }

    pub(super) fn stream(mut self) -> Result<Reply, String> {
        match self.model.stream(self.request) {
            Ok(stream) => Ok(Reply {
                stream: Some(stream),
                held: String::new(),
                record: self.record,
            }),
            Err(e) => {
                self.record.close(None, "error");
                Err(crate::chat::egress::rig_reason(&e))
            }
        }
    }
}

/// An answer as it is written.
pub(super) struct Reply {
    stream: Option<Streamed<Completion>>,
    held: String,
    record: Record,
}

impl Reply {
    /// The next piece of text, with the person's own data back in it; `None` at the end.
    pub(super) async fn next(&mut self) -> Option<String> {
        while let Some(item) = self.stream.as_mut()?.next().await {
            if matches!(item, Ok(Item::Event(_))) {
                let ms = self.record.started.elapsed().as_millis() as u64;
                self.record.first_ms.get_or_insert(ms);
            }
            let text = match item {
                Ok(Item::Event(StreamEvent::Text { text, .. })) => text,
                Ok(Item::Event(StreamEvent::Reasoning { text, .. })) => {
                    self.record.arrived += text.len() as u64;
                    continue;
                }
                Ok(_) => continue,
                Err(_) => break,
            };
            self.record.arrived += text.len() as u64;
            let text = self.restored(&text);
            if !text.is_empty() {
                return Some(text);
            }
        }
        match self.stream.take()?.finish().await {
            Ok(mut response) => self.record.close(Some(&mut response.usage), "done"),
            Err(_) => self.record.close(None, "error"),
        }
        let rest = std::mem::take(&mut self.held);
        let rest = self.record.redactions.restore(&rest);
        (!rest.is_empty()).then_some(rest)
    }

    fn restored(&mut self, text: &str) -> String {
        if self.record.redactions.is_empty() {
            return text.to_string();
        }
        privacy::restore_streamed(&self.record.redactions, &mut self.held, text)
    }
}

/// The trace of a request, closed once: when the answer ends, or when the app that asked leaves.
struct Record {
    config_dir: PathBuf,
    run: String,
    reference: String,
    started: std::time::Instant,
    /// Tokens sent, and bytes that came back: what an answer that broke off is counted by.
    sent: u64,
    arrived: u64,
    first_ms: Option<u64>,
    redactions: privacy::Redactions,
    closed: bool,
}

impl Record {
    fn close(&mut self, usage: Option<&mut Usage>, outcome: &str) {
        if std::mem::replace(&mut self.closed, true) {
            return;
        }
        let broke = usage.is_none() && self.arrived > 0;
        let mut broken = Usage::new();
        if broke {
            broken.input_tokens = Some(self.sent);
            broken.output_tokens = Some(self.arrived / 4);
        }
        let usage = usage.unwrap_or(&mut broken);
        // The run is in no conversation, which would hold an unpriced model's estimate.
        let estimate = pricing::settle(&self.config_dir, &self.reference, usage);
        let millis = self.started.elapsed().as_millis() as u64;
        let (ended, error) = match outcome {
            "done" => ("ok", None),
            "cancelled" => ("stopped", None),
            _ if broke => ("failed", Some("broke_off")),
            _ => ("failed", Some("failed")),
        };
        let call = traces::ModelCall {
            model: self.reference.clone(),
            millis,
            first_ms: self.first_ms,
            outcome: ended,
            error,
            ..Default::default()
        };
        let call = traces::spending(call, usage, estimate, broke);
        traces::model_call(&self.config_dir, &self.run, &call);
        traces::end_run(&self.config_dir, &self.run, outcome, Some(millis));
    }
}

impl Drop for Record {
    fn drop(&mut self) {
        self.close(None, "cancelled");
    }
}
