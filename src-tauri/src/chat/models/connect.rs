//! Connecting to a model by its reference, and one-off requests for text with the backup model
//! as a fallback: what the engine, the app's own errands and the recorder all use.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, SystemTime};

use crate::chat::error::ChatError;
use rig_core::completion::CompletionRequest;
use rig_core::operation::Completion;
use rig_core::DynModel;

use crate::chat::providers;

/// The client for the model `reference` stands for. Every caller gets it from here, so with Privado
/// on none gets one for a model elsewhere ([`PRIVATE_CHAT`]), and one that has it from before sends
/// nothing more with it: Privado is read again before every request. Most ask first, for a model here
/// that takes its place ([`errand`], [`for_run`]) or to say no before a turn starts.
pub async fn connect_model(
    config_dir: &std::path::Path,
    reference: &str,
) -> Result<DynModel<Completion>, ChatError> {
    let resolved = concrete(config_dir, reference).await?;
    let reference = resolved.as_str();
    let file = providers::load(config_dir);
    if file.profiles.private && !crate::chat::profiles::runs_here(&file, reference) {
        return Err(ChatError::Invalid(PRIVATE_CHAT.into()));
    }
    if reference.starts_with("local/") {
        return crate::chat::local_models::connect(reference).await;
    }
    let (vendor, id) = providers::split_reference(reference)
        .ok_or_else(|| format!("`{reference}` is not a model reference"))
        .map_err(ChatError::Invalid)?;
    let settings = file.providers.get(vendor).cloned().unwrap_or_default();
    if vendor == "mistral"
        && (!settings.enabled
            || providers::mistral::specialist(id)
            || providers::mistral::inventory(&file).is_some_and(|i| !i.eligible(id)))
    {
        return Err(ChatError::Invalid(
            "This Mistral model is unavailable for chat. Choose another model in Settings.".into(),
        ));
    }
    let key = providers::key_of(vendor, &settings).await?;
    let here = crate::chat::profiles::runs_here(&file, reference);
    let dir = config_dir.to_path_buf();
    let pass = crate::chat::egress::Pass::by(move |url| {
        let stays = here && crate::chat::egress::on_this_computer(url);
        if !stays && crate::chat::egress::private_in(&dir) {
            return Err(ChatError::Invalid(PRIVATE_CHAT.into()));
        }
        Ok(())
    });
    let pass = if here { pass } else { pass.elsewhere() };
    providers::connect(reference, &settings, key, pass)
}

/// When a chat may be given to a program that answers in place of a model.
pub(in crate::chat) fn program_pass(config_dir: &std::path::Path) -> crate::chat::egress::Pass {
    let dir = config_dir.to_path_buf();
    let pass =
        crate::chat::egress::Pass::by(move |_| match crate::chat::egress::private_in(&dir) {
            true => Err(ChatError::Invalid(PRIVATE_CHAT.into())),
            false => Ok(()),
        });
    pass.elsewhere()
}

/// Records in the activity log that `request` is about to leave for `reference` for `purpose`,
/// when that model is not on this computer (the gate's own test, `artifact_gate::reader_of`):
/// provider, size, hash and the ids of the `artifacts` it carries, never its text (R6.11).
pub(crate) fn record_egress(
    config_dir: &std::path::Path,
    purpose: &str,
    conversation: &str,
    run: Option<&str>,
    reference: &str,
    request: &CompletionRequest,
    artifacts: Vec<String>,
) {
    use crate::chat::artifact_gate::{reader_of, Reader};
    if reader_of(config_dir, reference) == Reader::Cloud {
        crate::chat::audit::egress(
            config_dir,
            purpose,
            conversation,
            run,
            (reference, other_server(config_dir, reference)),
            request,
            artifacts,
        );
    }
}

/// The host `reference`'s requests go to, when the person gave its vendor another address than
/// its own.
fn other_server(config_dir: &std::path::Path, reference: &str) -> Option<String> {
    let vendor = reference.split('/').next()?;
    let address = providers::load(config_dir)
        .providers
        .get(vendor)?
        .base_url
        .clone()?;
    let host = url::Url::parse(address.trim())
        .ok()?
        .host_str()?
        .to_string();
    let own = providers::default_base_url(vendor)
        .and_then(|d| url::Url::parse(&d).ok()?.host_str().map(str::to_string));
    (own.as_deref() != Some(host.as_str())).then_some(host)
}

/// The model `reference` stands for now, as `connect_model` connects to it: the app's own errands
/// on Automático use its fast pin, else Rápido; a profile stands for the model it maps to.
pub(crate) async fn concrete(
    config_dir: &std::path::Path,
    reference: &str,
) -> Result<String, ChatError> {
    let routed = if reference == crate::chat::router::AUTO {
        crate::chat::router::errand_model(&providers::load(config_dir))
    } else {
        reference.to_string()
    };
    crate::chat::profiles::resolve_reference(config_dir, &routed).await
}

/// Said when Privado keeps an errand on this computer and there is no model here to do it. The
/// window lists it so it is translated (`chat/route-reason.ts`).
pub(crate) const PRIVATE_ERRAND: &str = "Not sent: Private keeps this on this computer, and there is no model here to do it. Download one under Settings → Model, or turn off Private.";

/// The model an errand outside a turn runs on (R5.8): the one `reference` stands for, except
/// that with Privado on a model elsewhere gives way to the model here nearest to Rápido, and with
/// none the errand is not sent ([`PRIVATE_ERRAND`]). A background errand skips quietly on that
/// error ([`skipped`]); one the person asked for shows it.
pub(crate) async fn errand(
    config_dir: &std::path::Path,
    reference: &str,
) -> Result<String, ChatError> {
    let concrete = concrete(config_dir, reference).await;
    let rungs = crate::chat::decisor::routing::AppRungs::new(config_dir);
    errand_on(&rungs, concrete).await
}

/// The model a run nobody watches turns on: a scheduled task, a Telegram message, the command
/// line, another agent's message. As [`errand`], nearest to Equilibrado (the everyday profile):
/// with Privado on and no model here, the run stops with [`PRIVATE_ERRAND`].
pub(crate) async fn for_run(
    config_dir: &std::path::Path,
    reference: &str,
) -> Result<String, ChatError> {
    let concrete = concrete(config_dir, reference).await;
    let rungs = crate::chat::decisor::routing::AppRungs::new(config_dir);
    stay_local(&rungs, concrete, crate::chat::profiles::Profile::Balanced).await
}

/// Said when, with Privado on, the person sends a message to a model they picked by name that is
/// not on this computer. The window offers "Use the local model" and "Turn off Private" with it
/// (`chat/live-turn.ts`); there is no setting to send it anyway.
pub(crate) const PRIVATE_CHAT: &str = "Not sent: Private is on and this model is not on this computer. Use the local model, or turn off Private.";

/// A turn on `reference` refused with [`PRIVATE_CHAT`] when [`refuses_turn`] says so (R5.8).
pub(crate) async fn refuse_turn(
    config_dir: &std::path::Path,
    reference: &str,
) -> Result<(), ChatError> {
    if refuses_turn(config_dir, reference).await {
        return Err(ChatError::Invalid(PRIVATE_CHAT.into()));
    }
    Ok(())
}

/// Whether the backup model `backup` may take over a turn: with Privado on, only one here.
pub(crate) fn may_take_over(config_dir: &std::path::Path, backup: &str) -> bool {
    let file = providers::load(config_dir);
    !file.profiles.private || crate::chat::profiles::runs_here(&file, backup)
}

/// Whether a turn on `reference` must be refused before anything is sent: Privado is on and
/// the model it stands for runs elsewhere (a cloud model or a coding agent program picked by
/// name). A profile with no model here is left to its own error.
async fn refuses_turn(config_dir: &std::path::Path, reference: &str) -> bool {
    let rungs = crate::chat::decisor::routing::AppRungs::new(config_dir);
    refuses_on(&rungs, concrete(config_dir, reference).await)
}

/// [`refuses_turn`] over the given rungs.
pub(crate) fn refuses_on(
    rungs: &dyn crate::chat::decisor::routing::Rungs,
    concrete: Result<String, ChatError>,
) -> bool {
    rungs.private() && concrete.is_ok_and(|m| !rungs.runs_here(&m))
}

/// [`errand`] over the given rungs (the app's, or a test's). A reference that does not resolve
/// with Privado on (a profile with no model here) is refused the same way.
pub(crate) async fn errand_on(
    rungs: &dyn crate::chat::decisor::routing::Rungs,
    concrete: Result<String, ChatError>,
) -> Result<String, ChatError> {
    stay_local(rungs, concrete, crate::chat::profiles::Profile::Fast).await
}

/// `concrete` without Privado; with it, `concrete` when it runs here, else the model here nearest
/// to `profile`, else [`PRIVATE_ERRAND`].
async fn stay_local(
    rungs: &dyn crate::chat::decisor::routing::Rungs,
    concrete: Result<String, ChatError>,
    profile: crate::chat::profiles::Profile,
) -> Result<String, ChatError> {
    if !rungs.private() {
        return concrete;
    }
    if let Some(model) = concrete.ok().filter(|m| rungs.runs_here(m)) {
        return Ok(model);
    }
    crate::chat::decisor::routing::stay_here(rungs, profile)
        .await
        .map(|(_, model)| model)
        .ok_or_else(|| ChatError::Invalid(PRIVATE_ERRAND.into()))
}

/// Whether `error` is Privado holding an errand back: a background errand then does nothing.
pub(crate) fn skipped(error: &ChatError) -> bool {
    error.to_string() == PRIVATE_ERRAND
}

/// `request` as one of the app's own errands sends it to `reference`. A built-in model that
/// thinks first spent on thinking the few hundred tokens a title or a suggestion may take: it said
/// nothing, and the person's next message waited for it. Its chat template has a switch for that.
pub(crate) fn as_errand(reference: &str, mut request: CompletionRequest) -> CompletionRequest {
    if crate::chat::local_models::is_built_in(reference) {
        let mut params = request
            .additional_params
            .take()
            .unwrap_or_else(|| serde_json::json!({}));
        params["chat_template_kwargs"] = serde_json::json!({ "enable_thinking": false });
        request.additional_params = Some(params);
    }
    request
}

/// One request for a text, for the app's own errands (titles, follow-ups, translations,
/// rewrites): when the model fails or does not answer in time, the backup model set under
/// Providers is tried once, as chats do. The error is the first model's, in plain words.
pub async fn ask_text(
    config_dir: &std::path::Path,
    reference: &str,
    request: CompletionRequest,
    secs: u64,
) -> Result<String, ChatError> {
    ask_text_gated(config_dir, reference, request, secs, None).await
}

/// The longest a background job waits for a service that asked to be left alone.
const ERRAND_PATIENCE: Duration = Duration::from_secs(30);

/// [`ask_text`] for a request that carries artifact content: the backup model is tried only
/// when `gate` lets it read what the request holds (R5.10).
pub(crate) async fn ask_text_gated(
    config_dir: &std::path::Path,
    reference: &str,
    request: CompletionRequest,
    secs: u64,
    gate: Option<&crate::chat::artifact_gate::Gate>,
) -> Result<String, ChatError> {
    let given = gate.map(|g| g.given()).unwrap_or_default();
    let tries = ask_in_turn(config_dir, reference, request, secs, gate);
    crate::chat::egress::only_while(given.open(config_dir), tries).await
}

/// The model, once more when the fault passes, then the backup model.
async fn ask_in_turn(
    config_dir: &std::path::Path,
    reference: &str,
    request: CompletionRequest,
    secs: u64,
    gate: Option<&crate::chat::artifact_gate::Gate>,
) -> Result<String, ChatError> {
    // With Privado on, an errand runs here or not at all (R5.8).
    let model = errand(config_dir, reference).await?;
    let reference = model.as_str();
    // What the last refusal asked for with `Retry-After`, in milliseconds.
    let asked = AtomicU64::new(0);
    let asked = &asked;
    let attempt = |reference: String, request: CompletionRequest| async move {
        let sent_to = concrete(config_dir, &reference).await?;
        let filtered = crate::chat::privacy::applies(config_dir, &sent_to, None);
        let model = connect_model(config_dir, &sent_to).await?;
        let mut request = as_errand(&sent_to, request);
        let redactions = crate::chat::privacy::filter(config_dir, &sent_to, &mut request, filtered);
        record_egress(
            config_dir,
            "errand",
            "",
            None,
            &sent_to,
            &request,
            gate.map(|g| g.sent()).unwrap_or_default(),
        );
        let response = tokio::time::timeout(Duration::from_secs(secs), model.call(request))
            .await
            .map_err(|_| "The provider did not answer in time.".to_string())
            .map_err(ChatError::Invalid)?
            .map_err(|e| {
                let wait = e
                    .report()
                    .retry_after(SystemTime::now())
                    .unwrap_or_default();
                asked.store(wait.as_millis() as u64, Relaxed);
                cortex_kernel::context::short_error(&crate::chat::egress::rig_reason(&e))
            })
            .map_err(ChatError::Invalid)?;
        let text = response.text();
        // A thinking model can spend a small budget on thought and say nothing.
        if text.trim().is_empty() {
            return Err(ChatError::Invalid("The model gave no text back.".into()));
        }
        Ok(redactions.restore(&text))
    };
    let first = match attempt(reference.to_string(), request.clone()).await {
        Ok(text) => return Ok(text),
        // A gateway that failed once (a 502, a timeout) usually answers a moment later: one more
        // try, so a background job (a title, a reflection) is not lost to a passing fault.
        // No sooner than the service asked; a longer wait than an errand is worth goes on to
        // the backup model instead.
        Err(e)
            if transient(&e.to_string())
                && Duration::from_millis(asked.load(Relaxed)) <= ERRAND_PATIENCE =>
        {
            log::warn!("{reference} failed ({e}); trying again");
            let pause = Duration::from_millis(asked.load(Relaxed)).max(Duration::from_secs(2));
            tokio::time::sleep(pause).await;
            match attempt(reference.to_string(), request.clone()).await {
                Ok(text) => return Ok(text),
                Err(e) => e,
            }
        }
        Err(e) => e,
    };
    let file = providers::load(config_dir);
    // With Privado on, a backup model in the cloud never takes over (R5.8).
    let private = file.profiles.private;
    match file
        .backup_model
        .clone()
        .filter(|b| b != reference)
        .filter(|b| !private || crate::chat::profiles::runs_here(&file, b))
        .filter(|b| gate.is_none_or(|g| g.fallback_allowed(config_dir, b)))
    {
        Some(backup) => {
            log::warn!("{reference} failed ({first}); trying the backup model {backup}");
            attempt(backup, request).await.map_err(|_| first)
        }
        None => Err(first),
    }
}

/// Whether a failed call is worth one more try: the provider or its gateway was unavailable for
/// a moment, not the request itself wrong.
fn transient(error: &str) -> bool {
    // An empty account does not fill in two seconds, though it may answer with 429 or 503.
    if error.contains(cortex_kernel::provider_error::OUT_OF_CREDIT) {
        return false;
    }
    let error = error.to_ascii_lowercase();
    [
        "status 500",
        "status 502",
        "status 503",
        "status 504",
        "status 429",
        "did not answer in time",
        "timed out",
        "connection reset",
        "connection closed",
        "error sending request",
    ]
    .iter()
    .any(|sign| error.contains(sign))
}

#[cfg(test)]
mod tests {
    use super::transient;

    #[test]
    fn a_passing_fault_is_tried_again_and_a_wrong_request_is_not() {
        assert!(transient(
            "ProviderResponseError: status 502 Bad Gateway: upstream request failed"
        ));
        assert!(transient("The provider did not answer in time."));
        assert!(transient("status 429 Too Many Requests"));
        assert!(!transient("status 401 Unauthorized: invalid api key"));
        assert!(!transient("status 400 Bad Request: unknown model"));
        assert!(!transient("The model gave no text back."));
        // An empty account may answer 429, and waiting does not fill it.
        assert!(!transient(
            "The provider account is out of credit. (status 429)"
        ));
    }
}

#[cfg(test)]
mod errand_tests;
