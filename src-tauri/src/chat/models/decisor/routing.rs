//! Automático with the Decisor (R5.8; report 05 §4.5 and §8.1): which profile answers a message,
//! whether a model on this computer is enough or the message goes to a stronger one, and the rule
//! that keeps personal data off cloud models in a private or local setup.
//!
//! Three typed questions: [`Mode`] (Rápido, Equilibrado or Inteligente), [`Escalate`] (answer
//! here or go to the strong rung) and [`Sensitive`] (does the text hold personal data or
//! secrets). [`route`] asks the first two and then [`enforce`]s the privacy rule, which reads no
//! probability of theirs: no answer, however confident, gets personal data past it.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;

use super::{cloud, local, Answer, Choice, Decisor, Guess, State, Tier};
use crate::chat::error::ChatError;
use crate::chat::profiles::{self, Profile};
use crate::chat::providers::{self, ModelView, ProvidersFile};
use crate::chat::router;
use crate::chat::store::RouteReason;

/// Report 05 §4.5: text the privacy question gives at least this to stays off the cloud.
const SENSITIVE_AT: f64 = 0.3;

/// Which profile answers a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Fast,
    Balanced,
    Smart,
}

impl Mode {
    pub(crate) fn profile(self) -> Profile {
        match self {
            Mode::Fast => Profile::Fast,
            Mode::Balanced => Profile::Balanced,
            Mode::Smart => Profile::Smart,
        }
    }

    /// The option name a profile is logged under, for a correction.
    pub(crate) fn of(profile: Profile) -> Mode {
        match profile {
            Profile::Fast => Mode::Fast,
            Profile::Balanced => Mode::Balanced,
            Profile::Smart => Mode::Smart,
        }
    }
}

impl Choice for Mode {
    const ID: &'static str = "mode";
    const QUESTION: &'static str =
        "Which model profile should answer this message: fast, balanced or smart?";
    // Report 05 §4.5: the mode is taken from 0.70.
    const THRESHOLD: f64 = 0.70;
    const ALL: &'static [Self] = &[Mode::Fast, Mode::Balanced, Mode::Smart];
    const HEURISTIC: Option<super::Heuristic> = Some(mode);

    fn name(self) -> &'static str {
        match self {
            Mode::Fast => "fast",
            Mode::Balanced => "balanced",
            Mode::Smart => "smart",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Mode::Fast => "a short or simple question, a rewrite or a translation",
            Mode::Balanced => "everyday writing, summing up or explaining",
            Mode::Smart => "a hard problem: code, analysis, planning, long or attached input",
        }
    }
}

/// `router::route`'s concrete signals are sure; its "quick message" default is only a lean
/// towards Rápido, below the threshold, so a decision model is asked.
fn mode(state: &State) -> Option<Guess> {
    let route = router::route(&state.text, state.images);
    let probabilities = if route.strong {
        vec![0.05, 0.05, 0.9]
    } else {
        vec![0.6, 0.3, 0.1]
    };
    Some(Guess {
        probabilities,
        reason: route.reason.into(),
    })
}

/// Whether a model on this computer answers well, or the message goes to the stronger one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Escalate {
    Answer,
    Escalate,
}

impl Choice for Escalate {
    const ID: &'static str = "escalate";
    const QUESTION: &'static str =
        "Can a small model running on this computer answer this message well?";
    // Report 05 §4.5: answer now only from 0.75.
    const THRESHOLD: f64 = 0.75;
    const ALL: &'static [Self] = &[Escalate::Answer, Escalate::Escalate];

    fn name(self) -> &'static str {
        match self {
            Escalate::Answer => "answer",
            Escalate::Escalate => "escalate",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Escalate::Answer => "yes: the small local model answers it well",
            Escalate::Escalate => "no: it needs a stronger model",
        }
    }
}

/// Whether the text holds personal data or secrets (report 05 §4.5, "privacidade").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sensitive {
    No,
    Yes,
}

impl Choice for Sensitive {
    const ID: &'static str = "sensitive";
    const QUESTION: &'static str = "Does this text contain personal data about someone (identity \
        or tax numbers, contacts, bank details, health) or secrets such as passwords or keys?";
    const THRESHOLD: f64 = 0.7;
    const ALL: &'static [Self] = &[Sensitive::No, Sensitive::Yes];
    const HEURISTIC: Option<super::Heuristic> = Some(sensitive);

    fn name(self) -> &'static str {
        match self {
            Sensitive::No => "no",
            Sensitive::Yes => "yes",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Sensitive::No => "nothing personal or secret",
            Sensitive::Yes => "personal data or a secret",
        }
    }
}

/// The privacy filter's verdict: sure when it finds something, silent otherwise (a phrase about
/// someone's health has no pattern; only a model can judge it).
fn sensitive(state: &State) -> Option<Guess> {
    filter_finds(&state.text).then(|| Guess {
        probabilities: vec![0.0, 1.0],
        reason: "the privacy filter found personal data".into(),
    })
}

/// Whether the privacy filter finds personal data (emails, phone-shaped numbers such as a NIF,
/// IBANs, card numbers) or a secret (passwords, keys, tokens) in `text`.
pub(crate) fn filter_finds(text: &str) -> bool {
    let mut redactions = crate::chat::privacy::Redactions::default();
    redactions.redact(text);
    !redactions.is_empty() || !crate::chat::privacy::sensitive_kinds(text).is_empty()
}

/// What Automático can answer with: each profile's model now, and the models on this computer.
#[async_trait]
pub(crate) trait Rungs: Send + Sync {
    /// Privado is on.
    fn private(&self) -> bool;
    /// The model `profile` answers with in Automático, as `vendor/model`; `None` when there is
    /// none.
    async fn model(&self, profile: Profile) -> Option<String>;
    /// A model on this computer for `profile`, or the nearest one there is.
    async fn local(&self, profile: Profile) -> Option<String>;
    /// Whether `model` runs on this computer.
    fn runs_here(&self, model: &str) -> bool;
}

/// The two Decisors a message is routed with.
pub(crate) struct Deciders {
    /// Mode and escalation: any tier the caller allowed.
    pub router: Decisor,
    /// Sensitivity: heuristics and the local model only, never the cloud.
    pub guard: Decisor,
}

/// What Automático chose for one message.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Routed {
    pub profile: Profile,
    pub model: String,
    pub reason: RouteReason,
    /// The mode decision's log id, for a correction.
    pub decision: Option<String>,
}

/// Picks the profile and the model for `state` (design D2), then applies [`enforce`].
pub(crate) async fn route(
    deciders: &Deciders,
    rungs: &dyn Rungs,
    state: &State,
) -> Result<Routed, ChatError> {
    let mode: Answer<Mode> = deciders.router.ask(state).await;
    let mut profile = mode.choice.profile();
    let mut reason = reason_of(&mode, state);
    // A profile with no model now answers with the nearest one that has one.
    let mut model = None;
    for p in nearest(profile) {
        if let Some(m) = rungs.model(p).await {
            profile = p;
            model = Some(m);
            break;
        }
    }
    let Some(mut model) = model else {
        let sensitive = is_sensitive(deciders, state).await;
        return Err(no_model(rungs.private(), sensitive));
    };
    let fast_here = rungs
        .model(Profile::Fast)
        .await
        .is_some_and(|m| rungs.runs_here(&m));
    if rungs.runs_here(&model) && profile != Profile::Smart {
        if let Some(strong) = rungs.model(Profile::Smart).await.filter(|s| *s != model) {
            let answer: Answer<Escalate> = deciders.router.ask(state).await;
            // Nobody could judge: the local model keeps it, as the keyword router did.
            let here = probability(&answer, Escalate::Answer);
            if answer.tier != Tier::None && here < Escalate::THRESHOLD {
                model = strong;
                profile = Profile::Smart;
                reason = RouteReason::Escalated;
            }
        }
    }
    let routed = Routed {
        profile,
        model,
        reason,
        decision: mode.log_id,
    };
    enforce(deciders, rungs, state, routed, fast_here).await
}

/// The hard privacy rule (design D4), after the Decisor and blind to its probabilities: with
/// Privado on, nothing goes to a cloud model; when Automático starts on this computer
/// (`fast_here`), text with personal data does not either. The message stays on a model here,
/// or the turn stops with a sentence that says why.
pub(crate) async fn enforce(
    deciders: &Deciders,
    rungs: &dyn Rungs,
    state: &State,
    routed: Routed,
    fast_here: bool,
) -> Result<Routed, ChatError> {
    let private = rungs.private();
    if rungs.runs_here(&routed.model) || !(private || fast_here) {
        return Ok(routed);
    }
    let sensitive = is_sensitive(deciders, state).await;
    if !private && !sensitive {
        return Ok(routed);
    }
    let Some((profile, model)) = stay_here(rungs, routed.profile).await else {
        return Err(no_model(private, sensitive));
    };
    Ok(Routed {
        profile,
        model,
        reason: if sensitive {
            RouteReason::Sensitive
        } else {
            RouteReason::Private
        },
        decision: routed.decision,
    })
}

/// The model on this computer nearest to `profile`, searched over the rungs from that profile
/// outwards: where the privacy rule above and an artifact's classification (R5.10) keep a turn.
pub(crate) async fn stay_here(rungs: &dyn Rungs, profile: Profile) -> Option<(Profile, String)> {
    for p in nearest(profile) {
        if let Some(m) = rungs.local(p).await.filter(|m| rungs.runs_here(m)) {
            return Some((p, m));
        }
    }
    None
}

/// The filter, then the guard's local model: p(Yes) from 0.3 counts. A guard nobody answered
/// for says nothing.
async fn is_sensitive(deciders: &Deciders, state: &State) -> bool {
    if filter_finds(&state.text) {
        return true;
    }
    let answer: Answer<Sensitive> = deciders.guard.ask(state).await;
    answer.tier != Tier::None && probability(&answer, Sensitive::Yes) >= SENSITIVE_AT
}

fn probability<C: Choice>(answer: &Answer<C>, option: C) -> f64 {
    answer
        .probabilities
        .iter()
        .find(|(c, _)| *c == option)
        .map_or(0.0, |(_, p)| *p)
}

/// The profile, then the others from nearest to farthest.
fn nearest(profile: Profile) -> [Profile; 3] {
    match profile {
        Profile::Fast => [Profile::Fast, Profile::Balanced, Profile::Smart],
        Profile::Balanced => [Profile::Balanced, Profile::Smart, Profile::Fast],
        Profile::Smart => [Profile::Smart, Profile::Balanced, Profile::Fast],
    }
}

/// Why, for the window: the heuristic's signal when the keywords decided, else what the chosen
/// profile is for.
fn reason_of(answer: &Answer<Mode>, state: &State) -> RouteReason {
    if answer.tier == Tier::Heuristic || answer.tier == Tier::None {
        let route = router::route(&state.text, state.images);
        if route.strong == (answer.choice == Mode::Smart) {
            return route.signal;
        }
    }
    match answer.choice {
        Mode::Fast => RouteReason::Simple,
        Mode::Balanced => RouteReason::Everyday,
        Mode::Smart => RouteReason::Hard,
    }
}

/// Said when the message cannot stay on this computer because there is no model here. The
/// window lists these sentences so they are translated (`chat/route-reason.ts`).
pub(crate) const SENSITIVE_PRIVATE: &str = "Not sent: this message has personal data and Private keeps it on this computer, but there is no model here to answer it. Set one up under Settings → Model, or remove the personal data.";
pub(crate) const SENSITIVE_LOCAL: &str = "Not sent: this message has personal data, so it stays on this computer, but there is no model here to answer it. Set one up under Settings → Model, or remove the personal data.";

fn no_model(private: bool, sensitive: bool) -> ChatError {
    ChatError::Invalid(
        match (private, sensitive) {
            (true, true) => SENSITIVE_PRIVATE,
            (false, true) => SENSITIVE_LOCAL,
            (true, false) => profiles::NO_LOCAL,
            (false, false) => profiles::NO_CLOUD,
        }
        .into(),
    )
}

/// Automático's rungs in the app: the advanced pins for Rápido and Inteligente when set (a cloud
/// pin is ignored with Privado on), else the profiles as `profiles::resolve` gives them.
pub(crate) struct AppRungs {
    dir: std::path::PathBuf,
    file: ProvidersFile,
    here: tokio::sync::OnceCell<Vec<ModelView>>,
}

impl AppRungs {
    pub(crate) fn new(config_dir: &Path) -> Self {
        AppRungs {
            dir: config_dir.to_path_buf(),
            file: providers::load(config_dir),
            here: tokio::sync::OnceCell::new(),
        }
    }

    fn pin(&self, profile: Profile) -> Option<String> {
        let pin = match profile {
            Profile::Fast => self.file.router_fast.as_ref(),
            Profile::Smart => self.file.router_strong.as_ref(),
            Profile::Balanced => None,
        }?;
        Some(pin.clone()).filter(|p| !p.is_empty() && (!self.private() || self.runs_here(p)))
    }
}

#[async_trait]
impl Rungs for AppRungs {
    fn private(&self) -> bool {
        self.file.profiles.private
    }

    fn runs_here(&self, model: &str) -> bool {
        profiles::runs_here(&self.file, model)
    }

    async fn model(&self, profile: Profile) -> Option<String> {
        // A pin may itself be a profile: it stands for that profile's model.
        let reference = self.pin(profile).unwrap_or_else(|| profile.reference());
        profiles::resolve_reference(&self.dir, &reference)
            .await
            .ok()
    }

    async fn local(&self, profile: Profile) -> Option<String> {
        if let Some(pin) = self.pin(profile).filter(|p| self.runs_here(p)) {
            return Some(pin);
        }
        let here = self
            .here
            .get_or_init(|| profiles::local_models(&self.file))
            .await;
        // The hardware table's model (R5.4), from the stored detection: routing never detects.
        let table = profiles::here(profile, false).await;
        profiles::pick_private(profile, &self.file, here, table)
    }
}

/// The Decisors the app routes with (design D3). The guard never has a cloud tier; the router
/// gets `cloud` (from [`cloud_reference`]) when there is one. `record` is false for a temporary
/// chat.
pub(crate) fn deciders(
    config_dir: &Path,
    cloud: Option<Arc<dyn cloud::CloudModel>>,
    record: bool,
) -> Deciders {
    let sidecar: Arc<dyn local::LocalSource> = Arc::new(local::SidecarSource);
    let mut router = Decisor::new().with_local(sidecar.clone());
    let mut guard = Decisor::new().with_local(sidecar);
    if let Some(model) = cloud {
        router = router.with_cloud(model);
    }
    if record {
        router = router.recording_to(config_dir);
        guard = guard.recording_to(config_dir);
    }
    Deciders { router, guard }
}

/// The model the router's cloud tier may use for `state`: Claude Haiku 5.5 on the cloud provider
/// the profiles use, when that provider lists it, Privado is off and the privacy filter finds
/// nothing in the text. `None` means no cloud request at all.
pub(crate) fn cloud_reference(config_dir: &Path, state: &State) -> Option<String> {
    let file = providers::load(config_dir);
    if file.profiles.private || filter_finds(&state.text) {
        return None;
    }
    let vendor = profiles::cloud_provider(&file)?;
    providers::cloud_provider_models(&file, &vendor)
        .iter()
        .any(|m| m.id == cloud::CLOUD_MODEL)
        .then(|| cloud::model_reference(&vendor))
}

/// The person's verdict on the reply whose turn ends at `index`: `profile` (`fast`, `balanced`
/// or `smart`) should have answered it. Stored on the route, and, when the decision was
/// logged, labelled in the Decisor log and the calibration refitted so the next decisions learn.
pub(crate) fn correct(
    config_dir: &Path,
    conversation: &mut crate::chat::store::Conversation,
    index: usize,
    profile: &str,
) -> Result<Option<super::log::LabelKind>, ChatError> {
    let mode = Mode::ALL
        .iter()
        .copied()
        .find(|m| m.name() == profile)
        .ok_or_else(|| ChatError::Invalid(format!("`{profile}` is not a profile.")))?;
    // The route of this turn: the last one at or before `index`, with no prompt after it.
    let typed = |m: &rig_core::completion::message::Message| {
        use rig_core::completion::message::{Message, UserContent};
        matches!(m, Message::User { content }
            if content.iter().any(|c| matches!(c, UserContent::Text(_))))
    };
    let at = conversation
        .routes
        .iter()
        .map(|(k, _)| *k)
        .filter(|k| *k <= index)
        .max()
        .filter(|k| {
            !conversation
                .messages
                .iter()
                .take(index + 1)
                .skip(*k)
                .any(typed)
        })
        .ok_or_else(|| {
            ChatError::Invalid("Automático did not choose this reply's model.".into())
        })?;
    let route = conversation
        .routes
        .iter_mut()
        .find(|(k, _)| *k == at)
        .map(|(_, r)| r)
        .ok_or_else(|| ChatError::internal("the route vanished"))?;
    route.corrected = Some(mode.name().into());
    let Some(decision) = route.decision.clone() else {
        return Ok(None);
    };
    let kind = super::log::label(config_dir, &decision, mode.name())?;
    // "Rápido (vetores)" learns from the verdict too: the message's vector joins the profile's
    // sum (R5.13). The text is read from the conversation, never stored by the Decisor.
    if let Some(text) = conversation.messages.get(at).and_then(user_text) {
        local::learn_in_background(Mode::ID, mode.name().into(), text);
    }
    if let Err(e) = super::log::refit(config_dir) {
        log::warn!("could not refit the Decisor's calibration: {e}");
    }
    Ok(Some(kind))
}

/// The text of a person's message, its parts joined.
fn user_text(message: &rig_core::completion::message::Message) -> Option<String> {
    use rig_core::completion::message::{Message, UserContent};
    let Message::User { content } = message else {
        return None;
    };
    let text: Vec<&str> = content
        .iter()
        .filter_map(|c| match c {
            UserContent::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect();
    (!text.is_empty()).then(|| text.join("\n"))
}

#[cfg(test)]
mod tests;
