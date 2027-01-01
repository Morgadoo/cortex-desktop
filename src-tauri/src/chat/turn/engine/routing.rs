//! Agents talking to each other, and a message routed to the agent that should answer it.

use super::*;
use crate::chat::error::ChatError;

use crate::chat::agents::standalone_team;
use crate::chat::artifact_gate::{Ask, Gate, GivenSoFar, Handed};
use crate::chat::references;

#[test]
fn implicit_routes_and_messages_exclude_project_roles() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut role = agents::templates().remove(0);
    role.id = "developer".into();
    agents::save(dir, role).unwrap();
    assert_eq!(standalone_team(dir).len(), 1);
    let project = serde_json::from_value(serde_json::json!({
        "id":"garden", "name":"Garden", "agentIds":["developer"]
    }))
    .unwrap();
    store::save_projects(dir, &[project]).unwrap();
    assert!(standalone_team(dir).is_empty());
}

/// `message_agent`: the receiving agent answers in a new chat of its own (unread, so the user
/// sees it), and its reply comes back as the tool's result.
pub(super) async fn message_agent(r: &Runner<'_>, arguments: &Value) -> tools::Outcome {
    let (host, config_dir, from_chat, from) = (r.host, r.config_dir, r.id, r.agent);
    let (scope, gate) = (r.scope, r.gate);
    let fail = |text: String| tools::Outcome {
        text,
        is_error: true,
    };
    let s = |k: &str| {
        arguments
            .get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string()
    };
    let team = standalone_team(config_dir);
    let Some(target) = agents::by_name(&team, &s("agent")).cloned() else {
        let names: Vec<&str> = team.iter().map(|a| a.name.as_str()).collect();
        return fail(format!(
            "There is no agent by that name. The agents are: {}.",
            names.join(", ")
        ));
    };
    if from.is_some_and(|f| f.id == target.id) {
        return fail("An agent cannot message itself.".into());
    }
    if s("message").is_empty() {
        return fail("Write the message.".into());
    }
    let paths: Vec<String> = arguments
        .get("files")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let files = match agents::read_shared(&paths, host.registry(), scope).await {
        Ok(f) => f,
        Err(e) => return fail(e.to_string()),
    };
    // Asked only once the message can be sent: the other agent works with its own permissions.
    let admitted = match r.admitted(agents::MESSAGE_AGENT, arguments, false).await {
        Ok(admitted) => admitted,
        Err(told) => return told,
    };
    // The yes is for the agent that the card was about, with what it could do then.
    let team = standalone_team(config_dir);
    let named = agents::by_name(&team, &s("agent"));
    let Some(target) = named
        .filter(|agent| admitted.about == Some(tools::page_of(agent)))
        .cloned()
    else {
        return fail("That agent changed meanwhile, so the message was not sent.".into());
    };
    let Some(depth) = host.chat_state().enter_message(agents::MAX_MESSAGE_DEPTH) else {
        return fail(
            "Messages are already going back and forth; answer with what you have.".into(),
        );
    };
    let sender = from.map_or_else(|| "the assistant".to_string(), |a| a.name.clone());
    let model = message_model(config_dir, from_chat, &target);
    let result = async {
        let model = model.ok_or_else(|| ChatError::Invalid(NO_OTHER_MODEL.into()))?;
        let model = crate::chat::connect::for_run(config_dir, &model).await?; // Privado: here.
        let id = uuid::Uuid::new_v4().to_string();
        let mut c = Conversation::new(id.clone(), None, Some(model.clone()));
        let stays = gate.stays(config_dir);
        c.confidential = crate::chat::artifact_gate::carries(config_dir, &model, stays)?;
        c.title = format!(
            "From {sender}: {}",
            s("message").chars().take(50).collect::<String>()
        );
        c.agent_id = Some(target.id.clone());
        c.unread = true;
        store::save_conversation(config_dir, &c)?;
        let cancel = host
            .chat_state()
            .begin(&id)
            .ok_or_else(|| ChatError::Invalid("That chat is busy.".into()))?;
        let request = TurnRequest {
            conversation_id: id.clone(),
            text: agents::message_text(&sender, &s("message"), &files),
            model,
            speed: if target.think {
                Speed::Think
            } else {
                Speed::Fast
            },
            // The sender's mode: the same person is (or is not) there to approve. From a chat in
            // Auto the other agent runs its code and makes its changes; from Ask it asks; from a
            // scheduled run nobody watches it stays unattended.
            approval: r.request.approval,
            agent_id: Some(target.id.clone()),
            ..TurnRequest::default()
        };
        // What the message says may come from what this chat read.
        if host.registry().outside(from_chat).seen() > 0 {
            host.registry().record_outside(&id, None);
        }
        let given = host.chat_state().part::<Handed>().to(&id, &gate.given());
        // A turn of its own, so the other agent's events stream to its chat as usual.
        let host = &set_to_work::SetToWork::by(host.clone(), from_chat);
        queue_turn(host, request, cancel)
            .await
            .map_err(|_| "The other agent's turn stopped.".to_string())
            .map_err(ChatError::Invalid)?;
        // Its answer can carry what it read, so it counts for this chat too.
        if host.registry().outside(&id).seen() > 0 {
            host.registry().record_outside(from_chat, None);
        }
        let reply = reply_for(config_dir, &id, gate, &given)?;
        if reply.trim().is_empty() {
            return Err(ChatError::Invalid(format!(
                "{} could not answer.",
                target.name
            )));
        }
        Ok::<String, String>(format!(
            "{} replied:\n\n{reply}\n\n(The exchange is kept in a chat under {} in the sidebar.)",
            target.name, target.name
        ))
        .map_err(ChatError::Invalid)
    }
    .await;
    drop(depth);
    match result {
        Ok(text) => tools::Outcome {
            text,
            is_error: false,
        },
        Err(e) => fail(e.to_string()),
    }
}

/// What the other agent answered in the chat `id`, for the sender whose `gate` it is. What that agent
/// was `given` counts for the sender from then on; refused when it stays and the sender does not.
fn reply_for(
    config_dir: &std::path::Path,
    id: &str,
    gate: &Gate,
    given: &GivenSoFar,
) -> Result<String, ChatError> {
    let done = store::load_conversation(config_dir, id)?;
    let stays = done.confidential || !given.may_leave(config_dir);
    if stays && !gate.stays(config_dir) {
        return Err(ChatError::Invalid(
            crate::chat::artifact_gate::KEPT_IN.into(),
        ));
    }
    gate.took(given);
    let last = done.messages.last();
    let answer = last.filter(|m| matches!(m, Message::Assistant(_)));
    Ok(answer
        .map(crate::chat::context::message_text)
        .unwrap_or_default())
}

/// The agents one of which would be chosen for the chat `request` starts; none when the chat
/// exists, has its agent or folder, or choosing is off.
pub(super) fn teams(dir: &std::path::Path, request: &TurnRequest) -> Vec<agents::Agent> {
    let chosen = request.agent_id.is_some()
        || request.workdir.is_some()
        // One that cannot be read is no new chat.
        || !matches!(store::find_conversation(dir, &request.conversation_id), Ok(None));
    if chosen || request.text.trim().is_empty() || !agents::routing_enabled(dir) {
        return Vec::new();
    }
    standalone_team(dir)
}

/// The orchestrator: a new Work chat goes to the agent that fits it best, when that is turned on
/// and one clearly fits; the chat says so. Any failure leaves the chat as it was.
pub(super) async fn route_to_agent(host: &dyn Host, mut request: TurnRequest) -> TurnRequest {
    let Ok(dir) = host.config_dir() else {
        return request;
    };
    let team = teams(&dir, &request);
    if team.is_empty() {
        return request;
    }
    // The fast model decides when Auto has one; otherwise the chat's own, which is also the one a
    // message with confidential content was kept on. Elsewhere such a message is not sent.
    let stays = reading_of(host, &dir, &request).ask();
    let here = stays.stays();
    let reference = crate::chat::router::models(&providers::load(&dir))
        .filter(|_| !here)
        .map_or_else(|| request.model.clone(), |(fast, _)| fast);
    let ask = CompletionRequest::new(Message::user(agents::route_prompt(&team, &request.text)));
    let asked = async {
        let (model, gate) =
            crate::chat::artifact_gate::for_chat(&dir, &reference, "", stays).await?;
        crate::chat::connect::ask_text_gated(&dir, &model, ask, 30, Some(&gate)).await
    };
    let reply = match asked.await {
        Ok(r) => r,
        Err(e) => {
            warn!("could not route the chat to an agent: {e}");
            return request;
        }
    };
    if let Some(agent) = agents::parse_route(&team, &reply) {
        info!("routed a new chat to {}", agent.name);
        request.agent_id = Some(agent.id.clone());
        request
            .route_notes
            .push(format!("Cortex handed this chat to {}.", agent.name));
    }
    request
}

/// Automático: the Decisor picks the profile and the model for this message (R5.8), the privacy
/// rule keeps personal data on this computer in a private or local setup, and the reply keeps
/// the reason. Any other model or profile is used as chosen: nothing is asked or logged.
pub(super) async fn auto_route(
    host: &dyn Host,
    mut request: TurnRequest,
) -> Result<TurnRequest, ChatError> {
    use crate::chat::decisor::routing::{self, AppRungs, Mode};
    use crate::chat::decisor::Choice;
    if request.model != crate::chat::router::AUTO {
        return Ok(request);
    }
    let dir = host.config_dir()?;
    let conversation = store::find_conversation(&dir, &request.conversation_id)?;
    // Regenerating: the message being answered again decides.
    let text = if !request.has_prompt() {
        conversation
            .as_ref()
            .and_then(|c| store::last_prompt(c).and_then(|i| c.messages.get(i)))
            .map(crate::chat::context::message_text)
            .unwrap_or_default()
    } else {
        request.text.clone()
    };
    let temporary = request.temporary || conversation.as_ref().is_some_and(|c| c.temporary);
    let state = crate::chat::decisor::State {
        text,
        images: request.images.len(),
    };
    // The cloud tier only when the Decisor may send this text out (design D3), and never for a
    // chat or a message with confidential content: the turn itself is kept here only later.
    let stays = reading_of(host, &dir, &request).ask();
    let reference = (!stays.stays()).then(|| routing::cloud_reference(&dir, &state));
    let mut cloud: Option<Arc<dyn crate::chat::decisor::cloud::CloudModel>> = None;
    if let Some(reference) = reference.flatten() {
        match host.connect_model(&reference).await {
            Ok(model) => {
                cloud = Some(Arc::new(crate::chat::decisor::cloud::Recorded {
                    model,
                    reference,
                    config_dir: dir.clone(),
                    conversation: request.conversation_id.clone(),
                }))
            }
            Err(e) => debug!("no cloud tier for the Decisor: {e}"),
        }
    }
    let deciders = routing::deciders(&dir, cloud, !temporary);
    let rungs = AppRungs::new(&dir);
    let routed = routing::route(&deciders, &rungs, &state);
    let routed = crate::chat::egress::only_while(move || !stays.stays(), routed).await?;
    info!(
        "Automático chose {} ({:?}): {:?}",
        routed.model, routed.profile, routed.reason
    );
    request.speed = request.speed.max(profile_speed(routed.profile));
    request.route = Some(crate::chat::store::RouteNote {
        profile: Mode::of(routed.profile).name().into(),
        model: routed.model.clone(),
        reason: routed.reason,
        decision: routed.decision,
        corrected: None,
    });
    request.model = routed.model;
    Ok(request)
}

/// A model profile (Rápido, Equilibrado, Inteligente): the turn runs on the model the profile maps
/// to now, and thinks at least as much as the profile implies. Runs after Auto, which may route
/// to a profile.
pub(super) async fn profile_route(
    host: &dyn Host,
    mut request: TurnRequest,
) -> Result<TurnRequest, ChatError> {
    let Some(profile) = crate::chat::profiles::Profile::parse(&request.model) else {
        return Ok(request);
    };
    request.model = crate::chat::profiles::resolve(&host.config_dir()?, profile).await?;
    request.speed = request.speed.max(profile_speed(profile));
    Ok(request)
}

/// The thinking a profile implies; the engine asks for it only from models that can reason.
fn profile_speed(profile: crate::chat::profiles::Profile) -> Speed {
    match profile {
        crate::chat::profiles::Profile::Fast => Speed::Fast,
        crate::chat::profiles::Profile::Balanced => Speed::Low,
        crate::chat::profiles::Profile::Smart => Speed::Think,
    }
}

/// What a turn, or an errand on its text, does with the confidential content it would read
/// (R5.10). What is there and cannot be read counts as confidential.
#[derive(Debug, Default, PartialEq)]
pub(super) enum Needs {
    /// There is none.
    #[default]
    Nothing,
    /// Only what surrounds the chat, its project's notebook or decision log, is confidential, by
    /// title. A model elsewhere answers without it: a question that does not refer to it is not a
    /// question about it.
    LeaveOut(Vec<String>),
    /// The chat holds or read such content, or what was written refers to some: neither goes to a
    /// model elsewhere.
    StayHere,
}

impl Needs {
    pub(super) fn stay_here(&self) -> bool {
        *self == Needs::StayHere
    }
}

/// [`needs`], to be asked again as things are then: a model is reached only after waits.
pub(crate) struct Reading {
    cache: Arc<TurnStateCache>,
    dir: std::path::PathBuf,
    /// The chat as it was, for one that is not saved.
    chat: Option<Conversation>,
    id: Option<String>,
    new_in: Option<String>,
    text: String,
}

impl Reading {
    pub(super) fn now(&self) -> Needs {
        let saved = (self.id.as_deref()).map(|id| store::find_conversation(&self.dir, id));
        let saved = match saved.transpose() {
            Ok(saved) => saved.flatten(),
            Err(e) => {
                warn!("a chat that cannot be read counts as confidential: {e}");
                return Needs::StayHere;
            }
        };
        let chat = saved.as_ref().or(self.chat.as_ref());
        let id = self.id.as_deref().unwrap_or_default();
        let new_in = self.new_in.as_deref();
        needs(&self.cache.at(&self.dir), chat, id, new_in, &self.text)
    }

    pub(super) fn ask(self) -> Ask {
        Ask::new(move || self.now().stay_here())
    }
}

/// The reading for the turn `request` would start.
fn reading_of(host: &dyn Host, dir: &std::path::Path, request: &TurnRequest) -> Reading {
    Reading {
        cache: host.chat_state().part(),
        dir: dir.to_path_buf(),
        chat: None,
        id: Some(request.conversation_id.clone()),
        new_in: request.project_id.clone(),
        text: request.text.clone(),
    }
}

/// Whether an errand on what the chat holds stays on this computer.
pub(super) fn chat_stays(
    host: &dyn Host,
    dir: &std::path::Path,
    conversation: &Conversation,
) -> Ask {
    let reading = Reading {
        cache: host.chat_state().part(),
        dir: dir.to_path_buf(),
        chat: Some(conversation.clone()),
        id: Some(conversation.id.clone()),
        new_in: None,
        text: String::new(),
    };
    reading.ask()
}

/// Whether what was written in the running chat `id`, also while the turn works, refers to something
/// that stays here. What the turn itself makes is no reason to stop it: its model wrote it.
pub(super) fn messages_stay(dir: &std::path::Path, id: &str) -> Ask {
    let (dir, id) = (dir.to_path_buf(), id.to_string());
    Ask::new(move || references::saved_chat_stays(&dir, &id))
}

/// Keeps the turn's searches here when its chat stays here.
pub(super) fn settle_question(
    host: &dyn Host,
    dir: &std::path::Path,
    conversation: &Conversation,
    gate: &Gate,
) {
    let cache = host.chat_state().part::<TurnStateCache>();
    let state = cache.at(dir);
    if needs(&state, Some(conversation), &conversation.id, None, "").stay_here() {
        gate.keep_question();
    }
}

/// Whether an errand on `text`, written in or taken from the chat `id`, stays on this computer: by
/// what the chat holds and refers to, and what the text itself refers to ([`needs`]).
pub(crate) fn text_stays(
    chats: &crate::chat::ChatState,
    dir: &std::path::Path,
    id: Option<&str>,
    text: &str,
) -> Ask {
    let reading = Reading {
        cache: chats.part(),
        dir: dir.to_path_buf(),
        chat: None,
        id: id.map(str::to_string),
        new_in: None,
        text: text.to_string(),
    };
    reading.ask()
}

/// Where a message goes: its chat, the project of one not saved yet, and its text so far.
#[derive(Default, serde::Deserialize)]
pub struct Place {
    chat: Option<String>,
    project: Option<String>,
    text: String,
}

/// Whether what is said for `place` stays on this computer: when a message written there would
/// ([`Reading`]). Of no chat, only Private keeps it here.
pub(crate) fn speech_stays(
    chats: &crate::chat::ChatState,
    dir: &std::path::Path,
    place: Option<Place>,
) -> Ask {
    let place = place.unwrap_or_default();
    let reading = Reading {
        cache: chats.part(),
        dir: dir.to_path_buf(),
        chat: None,
        id: place.chat,
        new_in: place.project,
        text: place.text,
    };
    reading.ask()
}

/// Whether the answer that the last turn of the chat `id` wrote stays on this computer: for what the
/// chat holds, or for what that turn was `given`.
pub(crate) fn answer_stays(
    chats: &crate::chat::ChatState,
    dir: &std::path::Path,
    id: &str,
    given: GivenSoFar,
) -> Ask {
    let (chat, dir) = (text_stays(chats, dir, Some(id), ""), dir.to_path_buf());
    Ask::new(move || chat.stays() || !given.may_leave(&dir))
}

/// The one reading of what the chat `id` holds and refers to, with the message `text` on the way:
/// for the turn and everything the app asks on the side. A chat not saved yet is in `new_in`.
pub(super) fn needs(
    state: &crate::chat::turn::state_cache::TurnState,
    conversation: Option<&Conversation>,
    id: &str,
    new_in: Option<&str>,
    text: &str,
) -> Needs {
    let dir = state.dir();
    if conversation.is_some_and(|chat| references::chat_stays(dir, chat))
        || references::text_stays(dir, text)
        || holds(state, conversation, id)
    {
        return Needs::StayHere;
    }
    let project = conversation.and_then(|c| c.project_id.as_deref());
    let Some(project) = project.or(new_in) else {
        return Needs::Nothing;
    };
    let (notebook, decisions) = state.project_classes(project);
    let around = notebook.into_iter().chain(decisions);
    let titles: Vec<String> = around
        .filter(|one| one.class.stays_here())
        .map(|one| one.title)
        .collect();
    match titles.is_empty() {
        true => Needs::Nothing,
        false => Needs::LeaveOut(titles),
    }
}

/// Whether the chat `id` made an artifact that stays here: its calls are in the history.
fn holds(
    state: &crate::chat::turn::state_cache::TurnState,
    conversation: Option<&Conversation>,
    id: &str,
) -> bool {
    let (made_here, unread) = state.chat_classes(id);
    if made_here.iter().any(|one| one.class.stays_here()) || unread.iter().any(|u| u.names(id)) {
        return true;
    }
    if unread.is_empty() {
        return false;
    }
    // Whose they are cannot be read either: the chat that made one names it.
    let messages = conversation.map(|c| serde_json::to_string(&c.messages).unwrap_or_default());
    messages.is_some_and(|m| unread.iter().any(|u| m.contains(&u.id)))
}

/// R5.10, after the model is concrete: a turn on a cloud model that would read confidential
/// content moves to the nearest model on this computer (R5.8's rungs), and the reply says why.
/// With none, a turn that has to stay stops with one sentence, and what only surrounds the chat is
/// left out, said in the chat. A program that answers in place of a model reads no artifact, and gets
/// no question about one.
pub(super) async fn classification_route(
    host: &dyn Host,
    request: TurnRequest,
) -> Result<TurnRequest, ChatError> {
    let dir = host.config_dir()?;
    let rungs = crate::chat::decisor::routing::AppRungs::new(&dir);
    classification_route_on(host, request, &rungs).await
}

/// [`classification_route`] over the given rungs: the models on this computer it may move to.
pub(super) async fn classification_route_on(
    host: &dyn Host,
    mut request: TurnRequest,
    rungs: &dyn crate::chat::decisor::routing::Rungs,
) -> Result<TurnRequest, ChatError> {
    use crate::chat::artifact_gate::{self, Reader};
    use crate::chat::decisor::routing::{self, Mode};
    use crate::chat::decisor::Choice;
    let dir = host.config_dir()?;
    if artifact_gate::reader_of(&dir, &request.model) == Reader::Here {
        return Ok(request);
    }
    store::find_conversation(&dir, &request.conversation_id)?;
    let needs = reading_of(host, &dir, &request).now();
    let program = crate::chat::external_turn::External::find(&dir, &request.model).is_some();
    if needs == Needs::Nothing || (program && !needs.stay_here()) {
        return Ok(request);
    }
    // A project role keeps the model it was given: it stops, or answers without what surrounds it.
    if request.project_agent.is_some() {
        return match needs.stay_here() {
            true => Err(ChatError::Invalid(artifact_gate::STOPPED.into())),
            false => Ok(request),
        };
    }
    let wanted = request
        .route
        .as_ref()
        .and_then(|r| Mode::ALL.iter().find(|m| m.name() == r.profile))
        .map_or(crate::chat::profiles::Profile::Balanced, |m| m.profile());
    if let Some((profile, model)) = routing::stay_here(rungs, wanted).await {
        info!("a confidential artifact keeps this turn on {model}");
        request.speed = request.speed.max(profile_speed(profile));
        let decision = request.route.take().and_then(|r| r.decision);
        request.route = Some(crate::chat::store::RouteNote {
            profile: Mode::of(profile).name().into(),
            model: model.clone(),
            reason: crate::chat::store::RouteReason::Confidential,
            decision,
            corrected: None,
        });
        request.model = model;
        return Ok(request);
    }
    if needs.stay_here() {
        return Err(ChatError::Invalid(artifact_gate::STOPPED.into()));
    }
    // The turn's gate leaves the rest out, and the turn says so in a notice of its own.
    Ok(request)
}

/// Privado's refusal of a model elsewhere (R5.8), recorded in the activity log as a denied
/// route with no content, so it is never logged as a request that left; else the route.
pub(super) async fn refuse_or_record(
    host: &dyn Host,
    config_dir: &std::path::Path,
    request: &TurnRequest,
    run: &str,
    conversation: &Conversation,
) -> Result<(), ChatError> {
    use crate::chat::audit::Outcome;
    let refused = crate::chat::connect::refuse_turn(config_dir, &request.model).await;
    let outcome = if refused.is_err() {
        Outcome::Denied
    } else {
        Outcome::Ok
    };
    record_route(host, config_dir, request, run, conversation, outcome);
    refused
}

/// The turn's route in the activity log (R6.11): the model, on this computer or not, the
/// profile, the Decisor's reason and its decision id, and the agent the chat runs as, which the
/// host also gives the turn's approvals.
fn record_route(
    host: &dyn Host,
    config_dir: &std::path::Path,
    request: &TurnRequest,
    run: &str,
    conversation: &Conversation,
    outcome: crate::chat::audit::Outcome,
) {
    use crate::chat::artifact_gate::{reader_of, Reader};
    let agent = conversation
        .agent_id
        .as_deref()
        .and_then(|a| crate::chat::agents::find(config_dir, a))
        .map(|a| a.name);
    host.act_as(agent.as_deref());
    use crate::chat::audit::{Entry, Kind, ModelUse, Outcome};
    let mut model = ModelUse::of(
        &request.model,
        reader_of(config_dir, &request.model) == Reader::Here,
    );
    if let Some(route) = &request.route {
        model.profile = Some(route.profile.clone());
        model.reason = serde_json::to_value(route.reason)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string));
        model.decision = route.decision.clone();
    }
    if outcome == Outcome::Denied {
        model.reason = Some("private".into());
    }
    crate::chat::audit::record(
        config_dir,
        Entry {
            agent,
            model: Some(model),
            run: Some(run.to_string()),
            ..Entry::new(Kind::Route, outcome, &request.conversation_id, "")
        },
    );
}

const NO_OTHER_MODEL: &str = "No model to run the other agent on.";

fn message_model(
    config_dir: &std::path::Path,
    from_chat: &str,
    target: &agents::Agent,
) -> Option<String> {
    target
        .model
        .clone()
        .or_else(|| {
            store::load_conversation(config_dir, from_chat)
                .ok()
                .and_then(|c| c.model)
        })
        .or(providers::load(config_dir).default_model)
}
