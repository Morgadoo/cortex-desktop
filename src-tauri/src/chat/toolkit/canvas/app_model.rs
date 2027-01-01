//! The `model` capability of mini apps (R5.10; report 09 §11.2): an app that declared `model`
//! asks for text through the host message bridge (`canvas/app-bridge.ts`), and the host answers
//! with the Rápido profile only, under the app's own classification.
//!
//! - Undeclared: refused without asking. Declared but not granted for the version that runs: the
//!   bridge asks the person, then [`grant`] records it from that version on (`app_permission.rs`).
//! - An app that also asks for a Ligação is refused unless the advanced setting "Apps may use
//!   the model and tools together" is on (decision B13, R6.10); its classification applies
//!   either way.
//! - The text the app sends goes through the artifact gate as the app's content: a confidential
//!   app is answered by a model on this computer, or not at all. No tools, no backup model.
//! - At most [`PER_HOUR`] calls an hour per app, [`MAX_CHARS`] characters in and [`MAX_TOKENS`]
//!   tokens out.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use cortex_artifacts::{ArtifactType, Capability, Classification, Envelope, Uuid7};
use cortex_store::artifacts::ArtifactStore;
use serde::Serialize;

use super::app_permission;
use crate::chat::artifact_gate::Gate;
use crate::chat::error::ChatError;
use crate::chat::profiles::Profile;

/// Calls an app may make in an hour (report 09 §11.2).
pub(crate) const PER_HOUR: usize = 50;
/// Characters of text an app may send in one call.
pub(crate) const MAX_CHARS: usize = 16_000;
/// Tokens an answer may take.
pub(crate) const MAX_TOKENS: u64 = 4_000;

/// Said when the app asked for `model` together with a Ligação and the setting is off.
pub(crate) const NEEDS_ADVANCED: &str = "This app asks for the model and a connection together, which needs the advanced setting “Apps may use the model and tools together”.";
/// Said when the app never declared `model`.
pub(crate) const UNDECLARED: &str = "This app did not ask to use a model.";

/// What a call got.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub(crate) enum AppAnswer {
    Answered {
        text: String,
        model: String,
    },
    /// The person has not allowed this version of the app yet; the bridge asks.
    NeedsApproval {
        title: String,
    },
}

/// The models an app's call may use, so tests use fake ones.
#[async_trait]
pub(crate) trait AppModels: Send + Sync {
    /// The model Rápido stands for now.
    async fn rapido(&self) -> Option<String>;
    /// The model on this computer nearest to Rápido.
    async fn here(&self) -> Option<String>;
    /// One answer from `model`, without tools.
    async fn complete(
        &self,
        model: &str,
        text: String,
        max_tokens: u64,
    ) -> Result<String, ChatError>;
}

/// The app's models: Rápido as `profiles::resolve` gives it, R5.8's rungs for a model here, and
/// one request with no backup model.
pub(crate) struct Installed<'a>(pub(crate) &'a Path);

#[async_trait]
impl AppModels for Installed<'_> {
    async fn rapido(&self) -> Option<String> {
        crate::chat::profiles::resolve(self.0, Profile::Fast)
            .await
            .ok()
    }

    async fn here(&self) -> Option<String> {
        use crate::chat::decisor::routing::{stay_here, AppRungs};
        stay_here(&AppRungs::new(self.0), Profile::Fast)
            .await
            .map(|(_, m)| m)
    }

    async fn complete(
        &self,
        model: &str,
        text: String,
        max_tokens: u64,
    ) -> Result<String, ChatError> {
        use rig_core::completion::{message::Message, CompletionRequest};
        let request = CompletionRequest::new(Message::user(text)).max_tokens(max_tokens);
        let mut request = crate::chat::connect::as_errand(model, request);
        let connected = crate::chat::connect::connect_model(self.0, model).await?;
        let redactions = crate::chat::privacy::filter(self.0, model, &mut request, false);
        crate::chat::connect::record_egress(
            self.0,
            "mini app",
            "",
            None,
            model,
            &request,
            Vec::new(),
        );
        let response = tokio::time::timeout(Duration::from_secs(120), connected.call(request))
            .await
            .map_err(|_| ChatError::Invalid("The model did not answer in time.".into()))?
            .map_err(|e| {
                ChatError::Invalid(cortex_kernel::context::short_error(
                    &crate::chat::egress::rig_reason(&e),
                ))
            })?;
        Ok(redactions.restore(&response.text()))
    }
}

/// Each app's calls in the last hour, kept while the app runs.
#[derive(Default)]
pub(crate) struct AppCalls(Mutex<HashMap<String, Vec<Instant>>>);

impl AppCalls {
    /// Counts one call of app `id`, or says no when it made [`PER_HOUR`] in the last hour.
    fn take(&self, id: &str) -> bool {
        let mut calls = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let times = calls.entry(id.to_string()).or_default();
        let hour_ago = Instant::now().checked_sub(Duration::from_secs(3600));
        times.retain(|t| hour_ago.is_none_or(|h| *t > h));
        if times.len() >= PER_HOUR {
            return false;
        }
        times.push(Instant::now());
        true
    }
}

fn app(store: &ArtifactStore, id: &str) -> Result<Envelope, ChatError> {
    let uuid: Uuid7 = id
        .parse()
        .map_err(|_| ChatError::Invalid("There is no such app.".into()))?;
    let envelope = store.load(&uuid)?;
    if envelope.artifact_type != ArtifactType::App {
        return Err(ChatError::Invalid("That artifact is not an app.".into()));
    }
    Ok(envelope)
}

/// Records what app `id` asks for, from the `canvas` tool: `model` and `connection:<server>`
/// (an MCP server's id, R6.10).
pub(in crate::chat) fn request(
    config_dir: &Path,
    id: &str,
    asked: &[String],
) -> Result<(), ChatError> {
    let mut wanted = Vec::new();
    for a in asked {
        match Capability::try_from(a.clone()) {
            Ok(c @ (Capability::Model | Capability::Connection(_))) => {
                if !wanted.contains(&c) {
                    wanted.push(c)
                }
            }
            _ => {
                return Err(ChatError::Invalid(format!(
                    "`{a}` is not a capability an app can ask for; use `model` or `connection:<server>`."
                )))
            }
        }
    }
    let store = ArtifactStore::local(config_dir);
    let envelope = app(&store, id)?;
    store.request_capabilities(&envelope.id, wanted)?;
    Ok(())
}

/// The person allowed app `id` to use a model while its version `version` ran.
pub(in crate::chat) fn grant(config_dir: &Path, id: &str, version: usize) -> Result<(), ChatError> {
    let store = ArtifactStore::local(config_dir);
    let envelope = app(&store, id)?;
    if !requested(&envelope, &Capability::Model) {
        return Err(ChatError::Invalid(UNDECLARED.into()));
    }
    let version = app_permission::running(&envelope, version)?;
    store.grant_capability(&envelope.id, Capability::Model, &version)?;
    Ok(())
}

fn requested(envelope: &Envelope, capability: &Capability) -> bool {
    envelope
        .capabilities
        .as_ref()
        .is_some_and(|c| c.requested.contains(capability))
}

/// Version `version` of app `id` asks for text: the checks in the module's comment, then Rápido (or a model here for
/// a confidential app) answers.
pub(in crate::chat) async fn ask(
    config_dir: &Path,
    models: &dyn AppModels,
    calls: &AppCalls,
    (id, version): (&str, usize),
    text: &str,
    max_tokens: Option<u64>,
) -> Result<AppAnswer, ChatError> {
    let envelope = app(&ArtifactStore::local(config_dir), id)?;
    if !requested(&envelope, &Capability::Model) {
        return Err(ChatError::Invalid(UNDECLARED.into()));
    }
    let connects = envelope.capabilities.as_ref().is_some_and(|c| {
        c.requested
            .iter()
            .any(|c| matches!(c, Capability::Connection(_)))
    });
    if connects && !crate::chat::privacy::load(config_dir).apps_model_with_connections {
        return Err(ChatError::Invalid(NEEDS_ADVANCED.into()));
    }
    let version = app_permission::running(&envelope, version)?;
    if !app_permission::covers(&envelope, &Capability::Model, &version) {
        return Ok(AppAnswer::NeedsApproval {
            title: envelope.title,
        });
    }
    if text.trim().is_empty() {
        return Err(ChatError::Invalid("Send some text.".into()));
    }
    if !calls.take(id) {
        return Err(ChatError::Invalid(format!(
            "This app asked for text {PER_HOUR} times in the last hour; try again later."
        )));
    }
    let class: Classification = envelope.classification;
    let rapido = models
        .rapido()
        .await
        .filter(|m| Gate::for_model(config_dir, m).admits(class));
    let reference = match rapido {
        Some(m) => m,
        None => models.here().await.unwrap_or_default(),
    };
    // The app's text is its own content: the gate decides, as for any artifact.
    let gate = Gate::for_model(config_dir, &reference);
    let text = crate::support::text::clip(text, MAX_CHARS);
    let Some(text) = gate
        .pass_artifact(&envelope.id.to_string(), &envelope.title, class, text)
        .filter(|_| !reference.is_empty())
    else {
        return Err(ChatError::Invalid(
            gate.sentence()
                .unwrap_or_else(|| crate::chat::profiles::NO_CLOUD.into()),
        ));
    };
    let max_tokens = max_tokens.unwrap_or(1_000).clamp(1, MAX_TOKENS);
    let answer = crate::chat::egress::only_while(
        gate.given().open(config_dir),
        models.complete(&reference, text, max_tokens),
    )
    .await?;
    Ok(AppAnswer::Answered {
        text: answer,
        model: reference,
    })
}

#[cfg(test)]
mod tests;
