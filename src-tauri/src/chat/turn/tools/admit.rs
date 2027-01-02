//! The gate of every tool call the engine makes (change `automatic-scope`, D7): it establishes
//! the facts, decides, hears whoever may still ask for a card, shows one card with every reason,
//! keeps what the person allowed, and decides again before the call is sent.

use std::path::Path;
use std::sync::Arc;

use cortex_kernel::approval::code_auto::{self as reader, Decision};
use cortex_kernel::approval::decide::{
    decide, still_covered, Effect, Facts, Keep, Mode, Outward, Place, Presence, Raised, Reason,
    Refusal, Verdict,
};
use cortex_kernel::approval::{Level, RiskLevel};
use cortex_tools::exposure::outside::{COMPUTER, SEND};
use cortex_tools::exposure::{opens_named, ApprovalReason};
use cortex_tools::progress::waits;
use futures::future::BoxFuture;
use serde_json::Value;

use super::facts::{self, Call};
use super::{approval_risk, code_auto, pushes, task_commands, ApprovalMode, ChatTool, Outcome};
use crate::chat::approval::Why;
use crate::chat::models::decisor::Decisor;
use crate::chat::scheduled_runs::{StepLeftOut, FILE_NOT_WRITTEN};
use crate::chat::turn::scope::current::{current, instructions, Current};
use crate::chat::webpage::BROWSER_VIEW;
use crate::chat::{agents, grants, sandbox, store};
use crate::tools::error::ToolError;
use crate::tools::registry::ApprovalDecision;
use crate::tools::session_scope::SessionScope;

/// Who may still ask for a card the rules do not show, and nothing else (D4).
pub(in crate::chat::turn) struct Opinions<'a> {
    pub notes: &'a code_auto::Notes,
    pub decisor: Arc<Decisor>,
    /// Whether the reviewer model the person chose asks, looked up only when nothing else does.
    pub review: Option<BoxFuture<'a, Option<Raised>>>,
}

/// A call that may be sent, with what it was admitted for.
pub(in crate::chat::turn) struct Admitted {
    /// What the chat may use now; the call runs within it.
    pub scope: SessionScope,
    pub facts: Facts,
    /// The person said yes to this very call.
    pub asked: bool,
    /// The untrusted-content gate needs no card of its own: the person answered it with this
    /// one, or the call can send nothing.
    pub confirmed: bool,
    /// What the card showed; null without one.
    pub shown: Value,
    /// Who or what the call was admitted for ([`facts::about`]).
    pub about: Option<String>,
}

/// Told of a call whose tool, or the agent it writes to, is not the one the person was asked about.
const ANOTHER: &str = "This call was not made: the tool changed, or the agent did, so an \
    earlier yes does not cover it. Look at what is available now before you go on.";

/// Told of a push that would no longer go where the card said.
const ELSEWHERE: &str = "This call was not made: while the approval waited, where it pushes to \
    changed, or Cortex can no longer tell, so the yes does not cover it. Tell the user, and push \
    again only if they still want it.";

/// Makes a card that shows more than the call's arguments, or says why the call is not made.
pub(in crate::chat::turn) type Card<'a> = BoxFuture<'a, Result<Value, Outcome>>;

/// What a card says about the untrusted-content gate, as it stands.
type Untrusted<'a> = &'a (dyn Fn(&SessionScope) -> Option<ApprovalReason> + Sync);

/// The call's facts now, within `turn`'s scope.
pub(super) async fn read(
    call: &Call<'_>,
    turn: &SessionScope,
    opinion: Option<Raised>,
) -> (Current, Facts) {
    // The first look for a sandbox asks Podman; the answer is kept.
    let _ = tokio::task::spawn_blocking(crate::tools::connectors::bash::sandbox_available).await;
    let now = current(call.host, call.dir, call.chat, turn);
    let facts = facts::gather(call, &now, opinion);
    (now, facts)
}

/// Whether the rules ask the person about `call` as things stand. `isolated`: what the app starts
/// itself goes to a sandbox where one runs, and a command left running where its folder's do.
pub(in crate::chat::turn) async fn may_ask(
    call: &Call<'_>,
    turn: &SessionScope,
    isolated: bool,
) -> bool {
    // The first look for a sandbox is `read`'s.
    let (dir, scope) = (call.dir.to_path_buf(), turn.clone());
    let command = facts::runs_command(call.tool);
    let found = move || match command {
        true => facts::isolates(&scope, &dir),
        false => crate::tools::connectors::bash::Backends::detect_for(&dir).any(),
    };
    let sandbox = isolated && tokio::task::spawn_blocking(found).await.unwrap_or(false);
    let call = Call {
        isolated: sandbox,
        ..*call
    };
    let call = super::saved::before(&call, turn).await;
    let (_, facts) = read(&call, turn, None).await;
    matches!(decide(&facts), Verdict::Ask { .. })
}

/// Whether `call` may be sent, after the person's answer where it asks. `Err` is what the model
/// is told instead.
pub(in crate::chat::turn) async fn admit(
    call: &Call<'_>,
    turn: &SessionScope,
    opinions: Option<Opinions<'_>>,
    untrusted: Untrusted<'_>,
    made: Option<Card<'_>>,
) -> Result<Admitted, Outcome> {
    let call = &super::saved::before(call, turn).await;
    // What the card is about: it may be something else by the time it is answered.
    let about = call
        .pin
        .map_or_else(|| facts::about(call), |pin| Some(pin.into()));
    if facts::about(call) != about {
        return Err(Outcome::err(ANOTHER));
    }
    let (mut now, mut facts) = read(call, turn, None).await;
    if let Some(why) = facts::folder_refused(call, &now) {
        return Err(Outcome::err(why));
    }
    still_on(call, &now.scope)?;
    let mut verdict = decide(&facts);
    let local = locality(call, &now, &facts);
    let mut heard = Heard::default();
    // Heard also where the agent asks first, so that its card shows every reason.
    let rules = decide(&Facts {
        raised: None,
        ..facts
    });
    if let (Verdict::Run, Some(opinions)) = (rules, opinions) {
        heard = opinions.hear(call, &facts, local).await;
        if heard.waited {
            (now, facts) = read(call, turn, heard.raised()).await;
            verdict = decide(&facts);
        }
    }
    let (mut why, shown) = match verdict {
        Verdict::Refuse(refusal) => return Err(refused(call, refusal)),
        Verdict::Ask { reason, keep } => {
            let shown = untrusted(&now.scope);
            let why = heard.why(call, &now, &facts, reason, keep, shown.clone());
            (why, shown)
        }
        Verdict::Run => {
            let confirmed = stays_local(call, &facts, local);
            let shown = untrusted(&now.scope).filter(|_| !confirmed);
            // No gate stands behind this one for what the app runs itself.
            let last = call.tool.connector_id.is_none();
            match (&shown, facts.presence) {
                (Some(_), _) if call.quiet => {
                    return Err(not_asked("the chat has read content from outside"));
                }
                (Some(_), Presence::Nobody) if last => {
                    return Err(declined_after_reading(call, shown.as_ref()))
                }
                // A routine's card waits as long as its others, which the registry's does not.
                (Some(_), presence) if last || presence == Presence::Pausing => {}
                _ => {
                    begins(call, facts.place);
                    return Ok(Admitted {
                        scope: now.scope,
                        confirmed,
                        facts,
                        asked: false,
                        shown: Value::Null,
                        about,
                    });
                }
            }
            let why = Why {
                confidential: call.confidential,
                untrusted: shown.clone(),
                gate: true,
                once_only: true,
                ..Why::default()
            };
            (why, shown)
        }
    };
    let content = match made {
        Some(made) => made.await?,
        None => call.input.clone(),
    };
    let to = pushes::to(call, &now, facts.place).await;
    why.pushes = to.as_deref().map(pushes::said);
    let card = card(call);
    let said = waits(call.host.approve(&card, &content, &why)).await;
    if said == ApprovalDecision::Deny {
        return Err(declined(call));
    }
    if facts::about(call) != about {
        return Err(Outcome::err(ANOTHER));
    }
    // The card may have waited for hours: what the chat may use is read again, before the yes keeps
    // anything. The person saw this very call, so what a worker read meanwhile is for the next one.
    let call = &Call {
        repository: super::saved::could_change_a_repository(call, turn).await,
        ..*call
    };
    let (after, again) = read(call, turn, heard.raised()).await;
    // No rule reads the switches, so the verdict is the same for a connection that is off.
    still_on(call, &after.scope)?;
    // A yes to an address that Cortex could not tell covers whatever it is.
    let known = to.as_ref().is_some_and(|to| !to.is_empty());
    if known && pushes::to(call, &after, again.place).await != to {
        return Err(Outcome::err(ELSEWHERE));
    }
    let covered = [false, facts.read_outside].into_iter().any(|read_outside| {
        let again = Facts {
            read_outside,
            ..again
        };
        still_covered(verdict, decide(&again))
    });
    if !covered {
        return Err(Outcome::err(
            "This call was not made: what this chat may use changed while the approval waited. \
             Look at what is available now before you go on.",
        ));
    }
    if !matches!(
        verdict,
        Verdict::Ask {
            keep: Keep::ReadOutside,
            ..
        }
    ) || !why.once_only
    {
        remember(call, &now, &facts, verdict, said, about.as_deref());
    }
    super::saved::allowed(turn, verdict);
    // With what the yes keeps.
    let (now, facts) = read(call, turn, heard.raised()).await;
    begins(call, facts.place);
    Ok(Admitted {
        // If the chat read more while the card was up, that gate asks on its own.
        confirmed: untrusted(&now.scope) == shown,
        scope: now.scope,
        facts,
        asked: true,
        shown: content,
        about,
    })
}

/// A connector's tool has the registry's gate still to pass, which marks it.
fn begins(call: &Call<'_>, place: Place) {
    // A connection's server may be anywhere.
    let known = matches!(
        call.tool.connector_id.as_deref(),
        Some("filesystem" | crate::chat::computer::CONNECTOR)
    );
    if known || facts::runs_code(call.tool) {
        cortex_tools::progress::runs_at(match place {
            Place::Isolated | Place::IsolatedOnline => "isolated",
            Place::Machine { .. } => "machine",
            Place::Host => "computer",
        });
    }
    if call.tool.connector_id.is_none() {
        cortex_tools::progress::begins();
    }
}

/// Refuses a call whose tool or connection the person has turned off.
fn still_on(call: &Call<'_>, scope: &SessionScope) -> Result<(), Outcome> {
    let Some(connector) = call.tool.connector_id.as_deref() else {
        return Ok(());
    };
    let servers = call.host.chat_state().part::<crate::chat::openapi::Off>();
    if servers.has(call.dir, connector) {
        return Err(super::told(ToolError::ConnectorDisabled));
    }
    let (registry, gate) = (call.host.registry(), super::gate_id(connector, call.target));
    let on = registry.still_on(gate, &call.tool.tool_name, Some(scope));
    on.map_err(super::told)
}

/// The mode the call is read in: a routine that waits for the person is a chat of theirs.
fn mode(call: &Call<'_>, facts: &Facts) -> ApprovalMode {
    match (facts.mode, facts.presence) {
        (Mode::Auto, Presence::Pausing) => ApprovalMode::Auto,
        _ => call.mode,
    }
}

/// How the Code folder's reader sees a call in Automatic where someone answers; `None` elsewhere.
fn locality(call: &Call<'_>, now: &Current, facts: &Facts) -> Option<Decision> {
    if !code_auto::enabled(mode(call, facts), &now.scope, call.dir) {
        return None;
    }
    let isolated = facts::place(call, now) == Place::Isolated;
    code_auto::decision(
        &now.scope,
        call.dir,
        call.chat,
        &facts::as_connector(call.tool),
        call.input,
        isolated,
    )
}

/// Whether the call can send nothing, which answers the untrusted-content gate without a card. The
/// chat's yes to work without isolation answers it too, for a command that names no program that
/// reaches other computers.
fn stays_local(call: &Call<'_>, facts: &Facts, local: Option<Decision>) -> bool {
    let tool = facts::as_connector(call.tool);
    let sandboxed = facts::runs_command(call.tool) && facts.place == Place::Isolated;
    let edit = call.tool.connector_id.as_deref() == Some("filesystem");
    let kept = local == Some(Decision::Review)
        && facts.held.without_isolation
        && !reader::names_network(&tool, call.input);
    local == Some(Decision::Run)
        || kept
        || sandboxed
        || (facts.task && edit && mode(call, facts) == ApprovalMode::Auto)
        || (facts.effect == Effect::Read && task_commands::reads_only(call.tool, call.input, false))
}

/// What the optional opinions said.
#[derive(Default)]
struct Heard {
    decisor: Option<RiskLevel>,
    review: Option<Raised>,
    /// Someone was asked, so time went by.
    waited: bool,
}

impl Heard {
    fn raised(&self) -> Option<Raised> {
        (self.decisor.map(|_| Raised::Decisor)).or(self.review)
    }

    /// Every reason the card shows, the rule's own first.
    fn why(
        &self,
        call: &Call<'_>,
        now: &Current,
        facts: &Facts,
        reason: Reason,
        keep: Keep,
        untrusted: Option<ApprovalReason>,
    ) -> Why {
        let mut own = facts::raised(call, now, facts.place, facts.effect);
        own.extend(self.review);
        let mut reasons: Vec<&'static str> = match reason {
            // What exactly it deletes says more, where a rule names it.
            Reason::Deletes => cortex_kernel::approval::risk(call.tool, call.input),
            _ => None,
        }
        .or(reason.why())
        .into_iter()
        .collect();
        // Also where the mode would have asked anyway.
        let lasts = |r: &Raised| *r == Raised::Stated || Reason::Raised(*r).lasting();
        let lasting = reason.lasting() || own.iter().any(lasts);
        for raised in own {
            let why = match raised {
                Raised::Stated => facts::stated(call.tool, call.input),
                other => other.why(),
            };
            // The rule's reason is one of these when nothing else asked.
            if reason == Reason::Raised(raised) {
                reasons.clear();
            }
            reasons.extend(why);
        }
        // Whatever else asks, the card says that a command runs on this computer.
        let command = facts::runs_code(call.tool);
        // Where the untrusted-content gate asks each time, a yes keeps nothing for the next one.
        let each_time =
            matches!(reason, Reason::ReadElsewhere | Reason::ReadThenActs) && untrusted.is_some();
        let here = matches!(reason, Reason::NoIsolation | Reason::OnComputer);
        if command && facts.place == Place::Host && !here {
            reasons.extend(Reason::OnComputer.why());
        }
        Why {
            confidential: call.confidential,
            reasons,
            lasting,
            decisor: self.decisor,
            untrusted,
            task: keep == Keep::Commands,
            chat: keep == Keep::WithoutIsolation,
            sites: (keep == Keep::Website)
                .then(|| crate::chat::webpage::sites(call.input))
                .flatten()
                .unwrap_or_default(),
            once_only: keep == Keep::Never || each_time,
            ..Why::default()
        }
    }
}

impl Opinions<'_> {
    async fn hear(self, call: &Call<'_>, facts: &Facts, local: Option<Decision>) -> Heard {
        let mut heard = Heard::default();
        // Nothing to add about what only reads, or what the person undoes in the app.
        let undone = Effect::Change { undo: true };
        if matches!(facts.effect, Effect::Read | Effect::Note | Effect::Keeps)
            || facts.effect == undone
            || facts.mode == Mode::Plan
            || call.mode.unattended()
        {
            return heard;
        }
        heard.decisor = match local {
            Some(Decision::Review) => {
                heard.waited = true;
                code_auto::review(
                    self.notes,
                    call.host,
                    self.decisor,
                    call.chat,
                    call.tool,
                    call.input,
                )
                .await
            }
            Some(_) => None,
            // The sandbox is its own answer.
            None if facts.effect == Effect::Code
                && facts.place == Place::Isolated
                && facts.mode == Mode::Auto =>
            {
                None
            }
            None => {
                heard.waited = true;
                approval_risk::assess(self.decisor, Level::Allow, call.tool, call.input, call.mode)
                    .await
                    .decisor
            }
        };
        if let (None, None, Some(review)) = (facts.raised, heard.decisor, self.review) {
            heard.waited = true;
            heard.review = review.await;
        }
        heard
    }
}

/// The tool as the card shows it: what the engine runs itself is named by where it runs.
fn card(call: &Call<'_>) -> ChatTool {
    let mut tool = facts::as_connector(call.tool).into_owned();
    if facts::is_native_code(call.tool) {
        tool.connector_id = Some("sandbox".into());
    } else if tool.name == crate::chat::webpage::BROWSER_ACT {
        tool.connector_id = Some("browser".into());
    }
    tool
}

/// Keeps what the answer to `verdict`'s card allows beyond this call, in the task's or chat's own
/// name.
fn remember(
    call: &Call<'_>,
    now: &Current,
    facts: &Facts,
    verdict: Verdict,
    said: ApprovalDecision,
    about: Option<&str>,
) {
    let Verdict::Ask { reason, keep } = verdict else {
        return;
    };
    let always = said == ApprovalDecision::Always;
    // A yes that lets the chat's commands run on this computer is given knowing what the chat had
    // read when it was asked.
    let commands = facts.place == Place::Host && facts::runs_code(call.tool);
    let knows = |key: &str| {
        let (chat, registry) = (store::owner_chat(call.chat), call.host.registry());
        registry.allow_after_outside(chat, key, now.outside.seen());
    };
    if reason == Reason::ReadOutside
        || keep == Keep::WithoutIsolation
        || (always && commands && matches!(keep, Keep::OnComputer | Keep::Tool))
    {
        knows(COMPUTER);
    }
    if reason == Reason::ReadThenActs && facts.effect != Effect::Act {
        knows(SEND);
    }
    let acts = matches!(reason, Reason::ReadElsewhere | Reason::ReadThenActs);
    if acts || (always && keep == Keep::Website) {
        facts::act_keys(call)
            .iter()
            .flatten()
            .for_each(|key| knows(key));
    }
    let asks_first = |a: &agents::Agent| agents::asks_first(a, &call.tool.name);
    let asks_first = now.agent.as_ref().is_some_and(asks_first);
    let by_agent = reason == Reason::Raised(Raised::AskFirst);
    let agent = now.agent.as_ref().map(|a| a.name.as_str());
    let chat = store::owner_chat(call.chat);
    // An agent is in the key already.
    let pin = about.filter(|_| call.tool.name != agents::MESSAGE_AGENT);
    let grant = |key: &str| grants::grant_pinned(call.dir, chat, key, agent, pin);
    let tool = facts::as_connector(call.tool);
    let handover = about.filter(|_| call.tool.name == agents::MESSAGE_AGENT);
    let handover = handover.and_then(|about| about.split('\n').next());
    let key = &handover.map_or_else(
        || facts::grant_key(call, now, facts.place),
        grants::handover,
    );
    // "Always" also answers the agent's "ask first", which the card shows among its reasons.
    let own = task_commands::agent_key(&tool, facts.place);
    let can_keep = !matches!(keep, Keep::Never | Keep::ReadOutside | Keep::Website);
    if always && asks_first && own != *key && can_keep {
        grant(&own);
    }
    match keep {
        // Asked by its agent alone, a yes keeps no more than that.
        Keep::Tool if by_agent && own != *key => {}
        Keep::Tool
            if always && facts::is_native_code(call.tool) && facts.place == Place::Isolated =>
        {
            allow_native_code(call.dir, call.chat, &call.tool.name);
        }
        Keep::Tool if always => grant(key),
        // Any yes covers the folder's next isolated commands, as the card says, and no other.
        Keep::Commands => grant(task_commands::GRANT),
        // Any yes, as the card says; where the command left an isolation, only "Always allow".
        Keep::WithoutIsolation | Keep::OnComputer if always => grant(grants::WITHOUT_ISOLATION),
        Keep::WithoutIsolation => {
            let (chat, key) = (store::owner_chat(call.chat), grants::WITHOUT_ISOLATION);
            grants::grant_in_automatic(call.dir, chat, key, agent);
        }
        Keep::ReadOutside => {}
        Keep::Website if always => {
            for key in facts::act_keys(call).into_iter().flatten() {
                grant(&key);
            }
        }
        Keep::Never | Keep::Tool | Keep::Website | Keep::OnComputer => {}
    }
}

/// "Always allow" on isolated native code: every chat's, recorded, and turned off in Settings.
fn allow_native_code(dir: &Path, chat: &str, name: &str) {
    use crate::chat::audit::{record, Entry, Kind, Outcome};
    if let Err(e) = sandbox::set_always_allowed(dir, true) {
        log::warn!("could not save the code-run permission: {e}");
        return;
    }
    let entry = Entry {
        detail: "isolated code runs in every chat".into(),
        ..Entry::new(Kind::Grant, Outcome::Granted, chat, name)
    };
    record(dir, entry);
}

/// What the model is told of a call that was not made and nobody was asked about.
fn refused(call: &Call<'_>, refusal: Refusal) -> Outcome {
    let reason = match refusal {
        Refusal::Plan => {
            return Outcome::err(
                "Plan mode: nothing is changed yet. Do not retry; finish your investigation and \
                 present this step in your plan, so the user can approve the plan and switch modes.",
            )
        }
        Refusal::Nobody(reason) => reason,
    };
    let why = reason.why().unwrap_or(match reason {
        Reason::Authority => "it changes what the assistant may use, which the user approves",
        _ => "it asks first",
    });
    if call.quiet {
        return not_asked(why);
    }
    let step = left_out(call, reason);
    call.host.leaves_out(call.chat, step);
    match step {
        StepLeftOut::Changes => {
            return Outcome::err(
                "This scheduled run may not make changes, so the call was not made. Describe \
                 what you would have done instead; the user can allow changes for this task.",
            )
        }
        StepLeftOut::SendNotAllowed | StepLeftOut::Website => {
            return Outcome::err(
                "This run may not send messages or act on websites by itself, so the call was \
                 not made. Describe what you would have done instead; the user can allow it where \
                 the run was set up.",
            )
        }
        _ => {}
    }
    Outcome::err(format!(
        "This call was not made: {why}, and nobody is watching this run to approve it. Describe \
         what you would have run instead."
    ))
}

/// What a scheduled run's result says of a call it did not make for `reason`.
fn left_out(call: &Call<'_>, reason: Reason) -> StepLeftOut {
    let connector = call.tool.connector_id.as_deref();
    let own = [None, Some("bash"), Some("filesystem"), Some("browser")];
    match reason {
        Reason::Outside(Outward::Publish) => StepLeftOut::Publish,
        Reason::Outside(Outward::Pay) => StepLeftOut::Pay,
        Reason::Outside(Outward::Send) | Reason::Website
            if crate::settings::always_ask_to_send(call.dir) =>
        {
            StepLeftOut::Send
        }
        Reason::Outside(Outward::Send) => StepLeftOut::SendNotAllowed,
        Reason::Deletes => StepLeftOut::Delete,
        Reason::Protected(_) | Reason::Authority | Reason::Handover => StepLeftOut::Protected,
        Reason::Website => StepLeftOut::Website,
        Reason::Mode => StepLeftOut::Changes,
        Reason::NoIsolation | Reason::OnComputer | Reason::Network => StepLeftOut::Isolation,
        Reason::ReadOutside | Reason::ReadElsewhere | Reason::ReadThenActs => {
            StepLeftOut::AfterReading
        }
        Reason::Raised(Raised::AskMore) => StepLeftOut::Protected,
        Reason::Raised(Raised::AskFirst) => StepLeftOut::AskFirst,
        Reason::Unknown if !own.contains(&connector) => StepLeftOut::Service,
        Reason::Unknown | Reason::Raised(_) => StepLeftOut::Unclear,
    }
}

/// What the model is told of a call that the untrusted-content gate asked about and nobody
/// approved. A run nobody watches says so in its result. The runner adds where the text of a file
/// can go instead; a move or a delete has none.
pub(super) fn declined_after_reading(call: &Call<'_>, why: Option<&ApprovalReason>) -> Outcome {
    if !call.mode.unattended() || call.host.waits_for_approval(call.chat) {
        return Outcome::err("tool call not approved");
    }
    let file = why.is_some_and(|why| why.kind == "untrusted_write");
    if file && matches!(call.tool.tool_name.as_str(), "fs_write" | "fs_edit") {
        let step = StepLeftOut::FileAfterReading;
        call.host.leaves_out(call.chat, step);
        return Outcome::err(FILE_NOT_WRITTEN);
    }
    let step = match names_page(call) {
        true => StepLeftOut::PageNotSaved,
        false => StepLeftOut::AfterReading,
    };
    call.host.leaves_out(call.chat, step);
    if file {
        return Outcome::err(
            "This call was not made: the chat has read content from outside, so moving or deleting \
             files needs the user's approval, and nobody is watching this run to give it. Leave \
             the files as they are, and say in your answer which ones you would have moved or \
             deleted, and where to.",
        );
    }
    Outcome::err(
        "This call was not made: the chat has read content from outside, and nobody is watching \
         this run to approve it. Describe what you would have run instead.",
    )
}

/// Whether the call opens a page that its routine's instructions name, which the person did not save.
fn names_page(call: &Call<'_>) -> bool {
    let tool = match (call.tool.connector_id.as_deref(), &*call.tool.name) {
        (Some("browser"), _) => call.tool.tool_name.as_str(),
        (None, BROWSER_VIEW) => "navigate",
        _ => return false,
    };
    let given = instructions(call.host, call.dir, call.chat);
    given
        .iter()
        .any(|(text, own)| !own && opens_named(tool, call.input, text))
}

/// What the model is told of a tool that the registry asks about, where nobody can answer.
pub(super) fn set_to_ask(call: &Call<'_>) -> Outcome {
    call.host.leaves_out(call.chat, StepLeftOut::Protected);
    Outcome::err(
        "This call was not made: this tool asks the user first, and nobody is watching this \
         run to approve it. Describe what you would have done instead.",
    )
}

/// What the app is told of its own call when only a card would let it run.
fn not_asked(why: &str) -> Outcome {
    Outcome::err(format!(
        "This call was not made: {why}, and the app does not ask about its own calls."
    ))
}

/// The chat shows this to the person too, under the picture or the animation it stopped.
fn declined(call: &Call<'_>) -> Outcome {
    let what = match facts::is_native_code(call.tool) {
        true => "to run this code",
        false => "this tool call",
    };
    Outcome::err(format!(
        "The user declined {what}. Do not retry it; ask what they would like instead."
    ))
}
