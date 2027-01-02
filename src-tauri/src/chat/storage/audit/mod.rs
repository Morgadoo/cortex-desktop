//! The activity log: the one audit record of every AI action (R6.11). Tool calls and their
//! approvals, the route and model of each turn, what was sent to a model in the cloud, "Always
//! allow" grants, agent runs and external agents' tool calls, each an [`Entry`] of a closed
//! [`Kind`].
//!
//! Kept on this computer under `chat/audit/`, always sealed with the at-rest key (whatever the
//! general switch says), in a hash chain ([`chain`]) that shows an edited or missing entry, for
//! a retention the person chooses. Exported as JSON Lines or CSV ([`export`]).
//!
//! Nothing secret and nothing confidential is written: [`record`] masks the vault's secrets and
//! anything shaped like a key before it hashes or stores an entry, and a tool call made after the
//! turn read confidential content keeps only ids and a hash ([`withheld`]).

mod chain;
mod export;
mod gap;
mod lines;
mod origin;

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[cfg(test)]
pub(crate) use chain::Hole;
#[cfg(test)]
pub(crate) use chain::{clear, retention, verify};
pub(crate) use chain::{entries, set_retention, summary, Retention};
pub(crate) use chain::{holes_of, mend, start_over, writable};
pub(crate) use export::{to_csv, to_jsonl};
pub(crate) use gap::{pending as gap, reason as why, Reason};
pub(crate) use lines::{lines, ActivityLine, Chats};
pub(crate) use origin::unmark_ordinary;
pub(crate) use origin::{from, in_run, is_temporary, mark_temporary, run, searching};

/// Characters kept of a call's arguments and result.
const KEEP: usize = 300;

/// What an entry records.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    /// A tool call ran.
    Tool,
    /// Someone (or the clock) decided an approval card.
    Approval,
    /// The model a turn ran on, and why.
    Route,
    /// A request left for a model that is not on this computer.
    Egress,
    /// "Always allow" for a tool in a chat.
    Grant,
    /// A grant taken back.
    Revoke,
    /// A scheduled or manual agent run started or ended.
    AgentRun,
    /// A tool call an external (ACP) agent reported.
    ExternalTool,
    /// The log was cleared: the entries before this one were removed on purpose.
    Cleared,
    /// Entries older than the retention were removed.
    Retention,
    /// The chain's head was missing and was rebuilt from the entries: newest entries removed
    /// with it would not show, so this says it happened.
    Rebuilt,
    /// An action inside an agent's own machine (R6.4): `start_machine`, or a `computer` call on
    /// its screen.
    Machine,
    /// A request an agent's machine made through its proxy (R6.12), let through or refused.
    MachineNetwork,
    /// Some activity before this entry could not be recorded.
    Gap,
}

/// How it ended.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Outcome {
    Ok,
    Error,
    Approved,
    ApprovedAlways,
    Denied,
    /// Nobody answered the card in time: the call did not run, but nobody refused it either.
    TimedOut,
    Sent,
    Granted,
    Revoked,
    Started,
    Done,
    Failed,
    Cleared,
    Pruned,
    Rebuilt,
    Missed,
}

/// Who decided an approval.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Decider {
    /// The person, on the card.
    User,
    /// The card's wait ran out.
    Timeout,
}

/// Where an approval was decided (R6.21).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Channel {
    Terminal,
    /// On the app's card.
    App,
    /// From the linked Telegram chat.
    Telegram,
}

/// The model a turn or a request used.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModelUse {
    /// `vendor/model`, as connected.
    pub model: String,
    /// The vendor: who received the request.
    pub provider: String,
    /// On this computer: nothing left it.
    pub local: bool,
    /// The profile that answered (`fast`, `balanced`, `smart`), when one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Why this model (the route's reason).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The Decisor's decision id, in its own log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<String>,
    /// The server a request went to, when its address was not the vendor's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
}

impl ModelUse {
    /// `reference` (`vendor/model`), local when it runs on this computer.
    pub(crate) fn of(reference: &str, local: bool) -> Self {
        ModelUse {
            model: reference.to_string(),
            provider: reference.split('/').next().unwrap_or_default().to_string(),
            local,
            ..ModelUse::default()
        }
    }
}

/// An artifact an entry is about: its id and, when known, the hash of what was used.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(crate) struct ArtifactRef {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

/// One entry. `seq` and `prev` are set by the log when it is recorded.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Entry {
    /// Its place in the chain, from 0, never reused.
    #[serde(default)]
    pub seq: u64,
    /// The hash of the entry before it.
    #[serde(default)]
    pub prev: String,
    pub at: DateTime<Utc>,
    pub kind: Kind,
    #[serde(default)]
    pub conversation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default)]
    pub tool: String,
    #[serde(default)]
    pub arguments: String,
    pub outcome: Outcome,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub millis: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decider: Option<Decider>,
    /// Where the person decided an approval.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<Channel>,
    /// Who decided from a messenger: its chat id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelUse>,
    /// Messages in a request sent out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub messages: Option<u32>,
    /// Bytes of a request sent out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    /// The hash of a request sent out, so a copy kept elsewhere can be matched without the log
    /// holding its text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artifacts: Vec<ArtifactRef>,
    /// The trace run (a turn) or the task an entry belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// An agent run's report, an artifact id: set once R6.8's run reports exist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    /// The names of the files a request carried. `None` in entries written before they were
    /// recorded, which is not the same as no files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<String>>,
    /// How many pictures a request carried.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub images: Option<u32>,
    /// A search's services each have an entry of their own: an entry without this is older.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub services_logged: bool,
    /// What one of the app's own requests was for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// From a temporary chat: no words or file names are kept.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub temporary: bool,
    /// For a gap: the first action not recorded, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<DateTime<Utc>>,
    /// For a gap: when the last action not recorded happened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<DateTime<Utc>>,
    /// For a gap: how many actions were not recorded, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missed: Option<u64>,
}

impl Entry {
    /// An entry of `kind` now, in `conversation`, about `tool`.
    pub(crate) fn new(kind: Kind, outcome: Outcome, conversation: &str, tool: &str) -> Self {
        Entry {
            seq: 0,
            prev: String::new(),
            at: Utc::now(),
            kind,
            conversation: conversation.to_string(),
            agent: None,
            tool: tool.to_string(),
            arguments: String::new(),
            outcome,
            detail: String::new(),
            millis: 0,
            decider: None,
            channel: None,
            by: None,
            model: None,
            messages: None,
            bytes: None,
            request_hash: None,
            artifacts: Vec::new(),
            run: None,
            report: None,
            files: None,
            images: None,
            services_logged: false,
            about: None,
            temporary: false,
            since: None,
            until: None,
            missed: None,
        }
    }
}

fn dir(config_dir: &Path) -> PathBuf {
    crate::chat::store::chat_dir(config_dir).join("audit")
}

/// The hex SHA-256 of `bytes`.
pub(crate) fn sha256(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes.as_ref()))
}

/// Whitespace folded and cut to [`KEEP`] characters.
fn short(text: &str) -> String {
    let t: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > KEEP {
        format!("{}…", crate::support::text::clip(&t, KEEP))
    } else {
        t
    }
}

/// `text` with the current call's vault secrets and anything shaped like a key or a labelled
/// password masked, then shortened. Masked before it is cut, so a cut cannot leave a key too
/// short to be recognised.
fn clean(text: &str) -> String {
    let text = crate::chat::vault::mask(text, &crate::chat::vault::current());
    short(&cortex_kernel::privacy::mask_secrets(&text).0)
}

/// What a tool entry keeps of a call made after the turn read confidential or restricted content:
/// the arguments' id fields and the hash and length of the arguments and of the result. A model
/// on this computer may quote such content in either, and the log keeps none of it.
fn withheld(arguments: &serde_json::Value, result: &str) -> (String, String) {
    let ids: serde_json::Map<String, serde_json::Value> = arguments
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, v)| {
            // Field names are model output too. A suffix alone could disclose text.
            let named = matches!(
                k.as_str(),
                "id" | "ids"
                    | "project_id"
                    | "projectId"
                    | "note_id"
                    | "noteId"
                    | "artifact_id"
                    | "artifactId"
                    | "conversation_id"
                    | "conversationId"
                    | "document_id"
                    | "documentId"
                    | "task_id"
                    | "taskId"
            );
            // Only what is shaped like the app's ids (UUIDs): a model could put anything under an
            // id's name, the confidential text included.
            let uuid = |v: &serde_json::Value| {
                v.as_str().is_some_and(|s| uuid::Uuid::parse_str(s).is_ok())
            };
            named
                && match v {
                    serde_json::Value::Array(items) => items.len() <= 20 && items.iter().all(uuid),
                    one => uuid(one),
                }
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let text = arguments.to_string();
    let arguments = format!(
        "sha256:{} ({} characters) {}",
        sha256(&text),
        text.chars().count(),
        serde_json::Value::Object(ids)
    );
    let result = format!(
        "withheld (confidential content) sha256:{} ({} characters)",
        sha256(result),
        result.chars().count()
    );
    (arguments, result)
}

/// Adds an entry: masked ([`clean`]), chained and sealed. Failing to log never stops a call: it
/// is reported in the app's log instead.
pub(crate) fn record(config_dir: &Path, entry: Entry) {
    if let Err(e) = append_masked(config_dir, entry) {
        log::warn!("could not add to the activity log: {e}");
        chain::missed(config_dir, &e);
    }
}

/// Build confidential metadata here, never by trusting a prefix in model output.
/// This retains the evidence of a confidential read even for search tools whose
/// ordinary arguments and results must be omitted altogether.
pub(crate) fn record_confidential_tool(
    config_dir: &Path,
    mut entry: Entry,
    arguments: &serde_json::Value,
    result: &str,
) {
    (entry.arguments, entry.detail) = withheld(arguments, result);
    if let Err(e) = append_clean(config_dir, entry) {
        log::warn!("could not add to the activity log: {e}");
        chain::missed(config_dir, &e);
    }
}

fn append_masked(
    config_dir: &Path,
    mut entry: Entry,
) -> Result<(), crate::support::error::StoreError> {
    use crate::chat::tool_names::{SEARCH_LIBRARY, SEARCH_PROJECT, VIDEO_EVIDENCE};
    // Tool outcomes and approval cards are separate events. Neither may reintroduce
    // the prompt, file name, source URL or passages omitted from the egress decision.
    if matches!(entry.kind, Kind::Tool | Kind::Approval)
        && matches!(
            entry.tool.as_str(),
            "generate_image" | "generate_video" | VIDEO_EVIDENCE | SEARCH_LIBRARY | SEARCH_PROJECT
        )
    {
        entry.arguments.clear();
        entry.detail.clear();
    }
    append_clean(config_dir, entry)
}

fn append_clean(
    config_dir: &Path,
    mut entry: Entry,
) -> Result<(), crate::support::error::StoreError> {
    entry.arguments = clean(&entry.arguments);
    entry.detail = clean(&entry.detail);
    entry.tool = short(&cortex_kernel::privacy::mask_secrets(&entry.tool).0);
    if origin::is_temporary(config_dir, &entry.conversation) {
        without_words(&mut entry);
    }
    for name in entry.files.iter_mut().flatten() {
        *name = clean(name);
    }
    chain::append(config_dir, entry)
}

/// What is left of an entry of a temporary chat: that something left, to whom and when.
fn without_words(entry: &mut Entry) {
    entry.temporary = true;
    entry.files = entry.files.as_ref().map(|_| Vec::new());
    if matches!(
        entry.kind,
        Kind::Tool | Kind::Approval | Kind::ExternalTool | Kind::Machine
    ) {
        let text = std::mem::take(&mut entry.arguments);
        let arguments = serde_json::from_str(&text).unwrap_or(serde_json::Value::String(text));
        (entry.arguments, entry.detail) = withheld(&arguments, &entry.detail);
        entry.detail = entry
            .detail
            .replace("confidential content", "temporary chat");
    }
}

/// A required receipt must also fail before startup or with a different profile loaded. What it
/// stands for does not happen when it cannot be written, so nothing is counted as a gap.
pub(crate) fn receipt(
    config_dir: &Path,
    entry: Entry,
) -> Result<(), crate::support::error::StoreError> {
    let path = dir(config_dir).join("head.json");
    chain::sealed(&path, "")?;
    append_masked(config_dir, entry)
}

/// One action inside `agent`'s machine: its `action` (`start_machine`, a click, a screenshot)
/// with its masked input, and how it ended. A screenshot's image is never kept; an error's text
/// is, cut short.
pub(crate) fn machine(
    config_dir: &Path,
    conversation: &str,
    agent: &str,
    input: &serde_json::Value,
    error: Option<&str>,
) {
    let action = input
        .get("action")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("computer");
    let (outcome, detail) = match error {
        None => (Outcome::Ok, String::new()),
        Some(e) => (Outcome::Error, e.to_string()),
    };
    record(
        config_dir,
        Entry {
            agent: Some(agent.to_string()),
            arguments: input.to_string(),
            detail,
            ..Entry::new(Kind::Machine, outcome, conversation, action)
        },
    );
}

/// How a machine's request through its proxy ended (R6.12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NetOutcome {
    /// Let through; `status` is the response's (200 for a tunnel, 0 when none came).
    Allowed { status: u16 },
    /// Refused by the proxy: not on the list, an address, a port, a private address.
    Denied { status: u16, reason: &'static str },
    /// Let through, but the name did not resolve or nothing answered.
    Failed { status: u16, reason: &'static str },
}

/// One request through an agent machine's proxy: who, where, how, how much. Never its path,
/// query, headers, cookies or body: the proxy does not hand them over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NetRequest {
    /// The agent's name.
    pub agent: String,
    /// `CONNECT`, `GET`, …; empty when the head could not be read.
    pub method: String,
    pub host: String,
    pub port: u16,
    pub outcome: NetOutcome,
    /// Bytes both ways.
    pub bytes: u64,
    pub millis: u64,
}

/// Records a request an agent's machine made through its proxy (R6.12): `host:port` as the
/// arguments, the method as the tool, the status and reason as the detail.
pub(crate) fn machine_network(config_dir: &Path, request: &NetRequest) {
    let (outcome, detail) = match request.outcome {
        NetOutcome::Allowed { status } => (Outcome::Ok, status.to_string()),
        NetOutcome::Denied { status, reason } => (Outcome::Denied, format!("{status} {reason}")),
        NetOutcome::Failed { status, reason } => (Outcome::Error, format!("{status} {reason}")),
    };
    let arguments = if request.host.is_empty() {
        "(unreadable request)".to_string()
    } else {
        format!("{}:{}", request.host, request.port)
    };
    record(
        config_dir,
        Entry {
            agent: Some(request.agent.clone()),
            arguments,
            detail,
            bytes: Some(request.bytes),
            millis: request.millis,
            ..Entry::new(Kind::MachineNetwork, outcome, "", &request.method)
        },
    );
}

impl Outcome {
    /// How a run ended: `done` with an answer, `failed` without.
    pub(crate) fn ended(answered: bool) -> Self {
        if answered {
            Self::Done
        } else {
            Self::Failed
        }
    }
}

/// An agent run started or ended. `report` is R6.8's run report, an artifact id, when it has one:
/// the hook that run reports fill in.
#[allow(clippy::too_many_arguments)]
pub(crate) fn agent_run(
    config_dir: &Path,
    task: &str,
    title: &str,
    agent: Option<&str>,
    conversation: &str,
    trigger: cortex_artifacts::RunTrigger,
    outcome: Outcome,
    report: Option<String>,
) {
    record(
        config_dir,
        Entry {
            agent: agent.map(str::to_string),
            // How it started: schedule, manual, folder, feed or api.
            detail: serde_json::to_value(trigger)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default(),
            run: Some(task.to_string()),
            report,
            ..Entry::new(Kind::AgentRun, outcome, conversation, title)
        },
    );
}

/// A request is about to leave for `reference`, a model not on this computer, for `purpose` (a
/// turn's step, an errand): who gets it, how big it is, its hash, the artifacts whose content it
/// carries and the names of its files. Never its text. An errand that no turn or chat was given
/// for takes them from [`from`].
pub(crate) fn egress(
    config_dir: &Path,
    purpose: &str,
    conversation: &str,
    run: Option<&str>,
    (reference, server): (&str, Option<String>),
    request: &rig_core::completion::CompletionRequest,
    artifacts: Vec<String>,
) {
    let body = serde_json::to_vec(request).unwrap_or_default();
    let origin = origin::origin().filter(|_| conversation.is_empty());
    let conversation = origin
        .as_ref()
        .map_or_else(|| conversation.to_string(), |o| o.conversation.clone());
    let run = run
        .map(str::to_string)
        .or_else(|| origin.as_ref().and_then(|o| o.run.clone()));
    let (files, images) = carried(request);
    // In another app's text a file's name is only text, which this log never holds.
    let from_app = origin.as_ref().is_some_and(|o| o.about == OTHER_APP);
    let mut model = ModelUse::of(reference, false);
    model.host = server;
    record(
        config_dir,
        Entry {
            model: Some(model),
            messages: Some(request.chat_history.len().min(u32::MAX as usize) as u32),
            bytes: Some(body.len() as u64),
            request_hash: Some(sha256(&body)),
            artifacts: artifacts
                .into_iter()
                .map(|id| ArtifactRef { id, sha256: None })
                .collect(),
            run,
            files: (!from_app).then_some(files),
            images: Some(images),
            about: origin.map(|o| o.about.to_string()),
            ..Entry::new(Kind::Egress, Outcome::Sent, &conversation, purpose)
        },
    );
}

/// What a request of the local API is about ([`from`]).
pub(crate) const OTHER_APP: &str = "other_app";

/// The most file names one entry keeps.
const FILES: usize = 20;

/// The names of the files and the number of pictures in what the person's messages carry.
fn carried(request: &rig_core::completion::CompletionRequest) -> (Vec<String>, u32) {
    use rig_core::completion::message::UserContent;
    let mut files: Vec<String> = Vec::new();
    let mut images = 0;
    for message in request.chat_history.iter() {
        let rig_core::completion::Message::User { content } = message.as_ref() else {
            continue;
        };
        for part in content.iter() {
            match part {
                UserContent::Text(t) => {
                    for (name, _) in crate::chat::storage::uploads::attachments(&t.text) {
                        if files.len() < FILES && !files.contains(&name) {
                            files.push(name);
                        }
                    }
                }
                UserContent::Image(_) => images += 1,
                _ => {}
            }
        }
    }
    (files, images)
}

/// Store keys are process-wide. Run the named fixture alone to avoid changing other tests' keys.
#[cfg(test)]
pub(crate) fn isolated(name: &str) -> bool {
    isolated_with_env(name, &[])
}

/// Set fixture variables only on the subprocess, never on the parallel test runner.
#[cfg(test)]
pub(crate) fn isolated_with_env(name: &str, vars: &[(&str, &str)]) -> bool {
    if std::env::var("CORTEX_RECEIPT_CHILD").as_deref() == Ok(name) {
        return true;
    }
    assert!(std::process::Command::new(std::env::current_exe().unwrap())
        .arg(name)
        .envs(vars.iter().copied())
        .env("CORTEX_RECEIPT_CHILD", name)
        .status()
        .unwrap()
        .success());
    false
}

#[cfg(test)]
mod recorded_tests;
#[cfg(test)]
mod tests;
