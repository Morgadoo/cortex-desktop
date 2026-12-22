//! The one answer to "may this tool call run?", for every surface (change `automatic-scope`).
//!
//! [`decide`] reads facts the app established and nothing else: no I/O, no model, and no field
//! for what the model says about its own action. The app calls it from group 5 of the change on;
//! until then it is compiled for tests only.

/// How much the person wants to be asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Ask,
    AcceptEdits,
    Plan,
    Auto,
}

/// Who can answer a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Watching,
    /// A routine that waits for an answer, perhaps for hours.
    Pausing,
    Nobody,
}

/// What reaches other people or money.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outward {
    Send,
    Publish,
    Pay,
}

/// What a call does, as the app works it out from the tool and its arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Reads, searches or shows something.
    Read,
    /// The assistant's own notes, plan, canvas and proposals, which the person edits in the app.
    Note,
    /// Changes files or the app's own things. `undo`: the app can put it back by itself.
    Change {
        undo: bool,
    },
    /// Runs a program or a command.
    Code,
    /// Deletes. `restorable`: named paths in a task's worktree, after the turn's restore point.
    Delete {
        restorable: bool,
    },
    Outside(Outward),
    /// Acts on a website.
    Act,
    /// Touches a place nobody may open for the assistant ahead of time; the reason is the card's.
    Protected(&'static str),
    /// Gives the assistant more power.
    Authority,
    /// Nothing the app knows says what it does.
    Unknown,
}

/// Where the call takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// A sandbox without a network.
    Isolated,
    IsolatedOnline,
    /// The agent's own machine.
    Machine {
        online: bool,
    },
    /// This computer.
    Host,
}

/// What the person allowed for this call, read now. Everything is false unless it could be read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    /// The person allowed commands in the call's folder.
    pub folder: bool,
    /// The person opened the network the code would have.
    pub network: bool,
    /// The chat may work here without isolation.
    pub without_isolation: bool,
    /// The chat may use this tool without asking.
    pub tool: bool,
    /// The code task's one yes for its sandboxed commands.
    pub commands: bool,
    /// The chat may act on every website, or on the machine, this call reaches.
    pub act: bool,
    /// A run nobody watches may send and act on websites.
    pub act_outside: bool,
}

/// An opinion that asks for a card the rules would not show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raised {
    /// The agent's "ask first" list.
    AskFirst,
    /// "Ask more often", in Code's settings.
    AskMore,
    Decisor,
    Reviewer,
    /// The chat read content from outside, or hidden text.
    Untrusted,
    /// The action says that it sends or pays, or does not say what it does.
    Stated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    pub mode: Mode,
    pub presence: Presence,
    pub effect: Effect,
    pub place: Place,
    pub held: Held,
    pub raised: Option<Raised>,
}

/// Why a call asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// The approval mode asks for every change.
    Mode,
    NoIsolation,
    Network,
    Website,
    Deletes,
    Outside(Outward),
    Protected(&'static str),
    Authority,
    Unknown,
    Raised(Raised),
}

/// What "Always allow" on the card keeps for the chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// Nothing: the yes counts once, whoever gives it.
    Never,
    Tool,
    Commands,
    WithoutIsolation,
    Website,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Plan mode: nothing changes yet.
    Plan,
    /// It would ask, and nobody can answer.
    Nobody(Reason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Run,
    Ask { reason: Reason, keep: Keep },
    Refuse(Refusal),
}

fn ask(reason: Reason, keep: Keep) -> Verdict {
    Verdict::Ask { reason, keep }
}

/// Whether the call runs, asks or is refused.
pub fn decide(facts: &Facts) -> Verdict {
    let verdict = match (rules(facts), facts.raised) {
        (Verdict::Run, Some(raised)) => ask(
            Reason::Raised(raised),
            if raised == Raised::AskFirst {
                Keep::Tool
            } else {
                Keep::Never
            },
        ),
        (verdict, _) => verdict,
    };
    let Verdict::Ask { reason, .. } = verdict else {
        return verdict;
    };
    let waits = match facts.presence {
        Presence::Watching => true,
        Presence::Pausing => !matches!(
            reason,
            Reason::Outside(_) | Reason::Protected(_) | Reason::Authority | Reason::Deletes
        ),
        Presence::Nobody => false,
    };
    if waits {
        verdict
    } else {
        Verdict::Refuse(Refusal::Nobody(reason))
    }
}

/// The rules in the order of the change's design (D3); the first that matches answers.
fn rules(facts: &Facts) -> Verdict {
    let held = &facts.held;
    let unwatched_may_act = facts.presence != Presence::Watching && held.act_outside;
    if matches!(facts.effect, Effect::Read | Effect::Note) {
        return Verdict::Run;
    }
    if facts.mode == Mode::Plan {
        return Verdict::Refuse(Refusal::Plan);
    }
    match facts.effect {
        Effect::Read | Effect::Note => Verdict::Run,
        Effect::Protected(why) => ask(Reason::Protected(why), Keep::Never),
        Effect::Authority => ask(Reason::Authority, Keep::Never),
        Effect::Outside(Outward::Send) if unwatched_may_act => Verdict::Run,
        Effect::Outside(what) => ask(Reason::Outside(what), Keep::Never),
        Effect::Unknown if held.tool => Verdict::Run,
        Effect::Unknown => ask(Reason::Unknown, Keep::Tool),
        Effect::Act if facts.place == (Place::Machine { online: false }) => Verdict::Run,
        Effect::Act if held.act || unwatched_may_act => Verdict::Run,
        Effect::Act => ask(Reason::Website, Keep::Website),
        Effect::Delete { restorable: true } if facts.place == Place::Isolated => in_scope(facts),
        Effect::Delete { .. } => ask(Reason::Deletes, Keep::Never),
        Effect::Change { undo: true } => in_scope(facts),
        Effect::Change { .. } | Effect::Code => match facts.place {
            Place::Isolated | Place::Machine { online: false } => in_scope(facts),
            Place::IsolatedOnline | Place::Machine { online: true }
                if held.network || matches!(facts.effect, Effect::Change { .. }) =>
            {
                in_scope(facts)
            }
            Place::IsolatedOnline | Place::Machine { online: true } => {
                ask(Reason::Network, Keep::Never)
            }
            Place::Host if held.without_isolation => in_scope(facts),
            Place::Host if held.folder => ask(Reason::NoIsolation, Keep::WithoutIsolation),
            Place::Host => ask(Reason::NoIsolation, Keep::Never),
        },
    }
}

/// A reversible or contained call, where only the approval mode is left to ask.
fn in_scope(facts: &Facts) -> Verdict {
    let edit = matches!(facts.effect, Effect::Change { .. });
    let command = facts.place == Place::Isolated && !edit;
    let kept = facts.held.tool || (command && facts.held.commands);
    match facts.mode {
        Mode::Plan => Verdict::Refuse(Refusal::Plan),
        Mode::Auto => Verdict::Run,
        Mode::AcceptEdits if edit => Verdict::Run,
        _ if kept || facts.place == (Place::Machine { online: false }) => Verdict::Run,
        _ if command => ask(Reason::Mode, Keep::Commands),
        _ => ask(Reason::Mode, Keep::Tool),
    }
}

/// Whether a yes given to `asked` still covers the call, decided again (`now`) just before it is
/// sent: the facts may have changed while the card waited. A card answers only its own question.
pub fn still_covered(asked: Verdict, now: Verdict) -> bool {
    match (asked, now) {
        (_, Verdict::Run) => true,
        (Verdict::Ask { reason: was, .. }, Verdict::Ask { reason: is, .. }) => was == is,
        _ => false,
    }
}

#[cfg(test)]
mod tests;
