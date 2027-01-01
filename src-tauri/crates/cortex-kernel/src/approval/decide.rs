//! The one answer to "may this tool call run?", for every surface (change `automatic-scope`).
//!
//! [`decide`] reads facts the app established and nothing else: no I/O, no model, and no field
//! for what the model says about its own action.

use super::{Outbound, OUTSIDE_SANDBOX, PUBLISHES_WORK};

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
    /// A routine that waits for an answer, perhaps for hours. It asks what a chat would ask and
    /// the person did not answer ahead of time (`act_outside`).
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
    /// Reads, searches or shows something, a command that is proven to only read included.
    Read,
    /// The assistant's own plan, canvas, tasks and proposals, which the person has in front of them.
    Note,
    /// Keeps something that later chats read (a memory, a page, an agent's notebook), or has a
    /// service that may be elsewhere make an image or a video.
    Keeps,
    /// Sets another agent to work, with that agent's own tools, folders and permissions.
    Handover,
    /// Changes files or the app's own things. `undo`: the app can put it back by itself.
    Change {
        undo: bool,
    },
    /// Runs a program or a command.
    Code,
    /// Deletes. `restorable`: named paths in a task's worktree, after the turn's restore point, or in
    /// a folder whose whole contents this request saved.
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
    /// A routine or a messenger may send and act on websites, as the person said when setting it
    /// up: "Send messages and act on websites". It covers nothing else.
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
    /// The reviewer said neither that the call may run nor why it may not.
    NoClearAnswer,
    /// The action says that it sends or pays, or does not say what it does.
    Stated,
    /// In a folder whose changes can be undone, this one could not be.
    NoRestorePoint(NoPoint),
    /// A command could change the hooks or settings of a repository inside the folder.
    Repository,
}

/// Why there is no restore point that would undo a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoPoint {
    FolderTooBig,
    FileTooBig,
    /// A yes to this one covers the rest of the request.
    NoRoom,
    Unreadable,
    /// The folder was saved without what Git ignores.
    LeftOut,
    /// The person did not want to wait for it.
    Skipped,
    Failed,
}

impl NoPoint {
    pub fn why(self) -> &'static str {
        match self {
            NoPoint::FolderTooBig => "it cannot be undone, because the folder is too big for a restore point (over 20,000 files or 2 GB, or a file over 256 MB)",
            NoPoint::FileTooBig => "it cannot be undone, because the file is too big for a restore point (over 256 MB)",
            NoPoint::NoRoom => "it cannot be undone, because there is no space left for a restore point",
            NoPoint::Unreadable => "it cannot be undone, because Cortex could not read a file it has to save first",
            NoPoint::LeftOut => "it cannot be undone, because the restore point leaves out folders that Git ignores",
            NoPoint::Skipped => "it cannot be undone, because you chose to go on without a restore point",
            NoPoint::Failed => "it cannot be undone, because the restore point could not be saved",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    pub mode: Mode,
    pub presence: Presence,
    pub effect: Effect,
    pub place: Place,
    /// The command asks to leave an isolation that is there. Allowing that is not yet allowing the
    /// chat's next ones: the person says so with "Always allow".
    pub leaves: bool,
    /// The chat read content from outside after the person said yes to what the call relies on:
    /// commands on this computer, sending, or acting on a website, whose own pages do not count.
    /// Nobody has said yes to one since. What a routine may send and do on websites was said before
    /// its run read anything.
    pub read_outside: bool,
    /// An isolated command of a code task or a Code folder, whose one yes covers the next ones.
    pub task: bool,
    pub held: Held,
    pub raised: Option<Raised>,
}

impl Facts {
    /// Whether the call changes files, which "Edits on its own" lets run. A change inside the app
    /// is another matter: that mode asks about it.
    fn edits_files(&self) -> bool {
        self.effect == (Effect::Change { undo: false })
    }
}

/// Why a call asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// The approval mode asks for every change.
    Mode,
    /// Files change here, where nothing isolates the work.
    NoIsolation,
    /// A command runs here, with the person's own access.
    OnComputer,
    /// The same, allowed before the chat read content that others may have written.
    ReadOutside,
    Network,
    Website,
    /// The same, allowed before the chat read content from anywhere else.
    ReadElsewhere,
    /// A run that may send and act on websites by itself read content from outside.
    ReadThenActs,
    Deletes,
    Outside(Outward),
    Protected(&'static str),
    Authority,
    Handover,
    Unknown,
    Raised(Raised),
}

impl Reason {
    /// The reason in a few words, for the card and for the model; `None` for what the card shows
    /// by itself.
    pub fn why(self) -> Option<&'static str> {
        match self {
            Reason::Mode | Reason::Authority => None,
            Reason::NoIsolation => Some("it would run on this computer, where nothing isolates it"),
            Reason::OnComputer => Some(OUTSIDE_SANDBOX),
            Reason::ReadOutside => Some(
                "this chat has read content from outside since you let it work on this computer",
            ),
            Reason::Network => Some("it can use the network"),
            Reason::Website => Some("it acts on a website"),
            Reason::ReadElsewhere => {
                Some("this chat has read content from somewhere else since you let it act there")
            }
            Reason::ReadThenActs => Some(
                "this chat has read content from outside since you let it send messages and act on websites by itself",
            ),
            Reason::Deletes => Some("it deletes something"),
            Reason::Outside(Outward::Publish) => Some(PUBLISHES_WORK),
            Reason::Outside(Outward::Send) => Some(Outbound::Sends.why()),
            Reason::Outside(Outward::Pay) => Some(Outbound::Pays.why()),
            Reason::Protected(why) => Some(why),
            Reason::Handover => {
                Some("it sets another agent to work, with that agent's own permissions")
            }
            Reason::Unknown => Some("Cortex cannot tell what it does"),
            Reason::Raised(raised) => raised.why(),
        }
    }

    /// Whether nothing can take back what a yes lets happen, or it opens what the app protects.
    pub fn lasting(self) -> bool {
        matches!(
            self,
            Reason::Outside(_)
                | Reason::ReadThenActs
                | Reason::Protected(_)
                | Reason::Authority
                | Reason::Deletes
                | Reason::Raised(Raised::NoRestorePoint(_) | Raised::Repository)
        )
    }
}

impl Raised {
    /// As [`Reason::why`]. The Decisor's level has a sentence of its own on the card.
    pub fn why(self) -> Option<&'static str> {
        match self {
            Raised::AskFirst => Some("this agent asks first before using it"),
            Raised::AskMore => Some("you chose to be asked more often"),
            Raised::Stated => Some("it sends or pays, or it does not say what it does"),
            Raised::Reviewer => Some("the reviewer model you chose wants you to look at it"),
            Raised::NoClearAnswer => Some(super::NO_CLEAR_ANSWER),
            Raised::NoRestorePoint(why) => Some(why.why()),
            Raised::Repository => Some("it could change a Git repository inside the folder, and what Git then runs by itself cannot be undone"),
            Raised::Decisor => None,
        }
    }
}

/// What "Always allow" on the card keeps for the chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// Nothing: the yes counts once, whoever gives it.
    Never,
    Tool,
    Commands,
    /// To work without isolation in this chat; any yes keeps it, as the card says.
    WithoutIsolation,
    /// The same, kept only by "Always allow": the command left an isolation that is there.
    OnComputer,
    /// To go on after what the chat has read so far; any yes keeps it, as the card says.
    ReadOutside,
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
    let every_time = matches!(facts.effect, Effect::Outside(_));
    let verdict = match (rules(facts), facts.raised) {
        (Verdict::Run, Some(raised)) => ask(
            Reason::Raised(raised),
            if raised == Raised::AskFirst && !every_time {
                Keep::Tool
            } else {
                Keep::Never
            },
        ),
        // The person chose a card for each of these, so no yes is kept.
        (Verdict::Ask { reason, .. }, Some(Raised::AskMore)) => ask(reason, Keep::Never),
        // These ask each time too: a yes kept here would change the question it answers. One about
        // what the chat read is not kept for the tool, and holds as elsewhere.
        (Verdict::Ask { reason, keep }, Some(Raised::NoRestorePoint(_) | Raised::Repository))
            if keep != Keep::ReadOutside =>
        {
            ask(reason, Keep::Never)
        }
        (verdict, _) => verdict,
    };
    let Verdict::Ask { reason, .. } = verdict else {
        return verdict;
    };
    if facts.presence == Presence::Nobody {
        Verdict::Refuse(Refusal::Nobody(reason))
    } else {
        verdict
    }
}

/// The rules in the order of the change's design (D3); the first that matches answers.
fn rules(facts: &Facts) -> Verdict {
    let held = &facts.held;
    let by_itself = facts.presence != Presence::Watching && held.act_outside;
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
        Effect::Act if facts.place == (Place::Machine { online: false }) => Verdict::Run,
        Effect::Outside(Outward::Send) | Effect::Act if by_itself && facts.read_outside => {
            ask(Reason::ReadThenActs, Keep::ReadOutside)
        }
        Effect::Outside(Outward::Send) | Effect::Act if by_itself => Verdict::Run,
        Effect::Outside(what) => ask(Reason::Outside(what), Keep::Never),
        // The person who watches asked for it and can undo it on its page.
        Effect::Keeps if facts.presence == Presence::Watching || held.tool => Verdict::Run,
        Effect::Keeps if facts.mode == Mode::Auto => Verdict::Run,
        Effect::Keeps => ask(Reason::Mode, Keep::Tool),
        Effect::Handover if held.tool => Verdict::Run,
        Effect::Handover => ask(Reason::Handover, Keep::Tool),
        Effect::Unknown if held.tool => Verdict::Run,
        Effect::Unknown => ask(Reason::Unknown, Keep::Tool),
        Effect::Act if held.act && facts.read_outside => {
            ask(Reason::ReadElsewhere, Keep::ReadOutside)
        }
        Effect::Act if held.act => Verdict::Run,
        Effect::Act => ask(Reason::Website, Keep::Website),
        Effect::Delete { restorable: true } if facts.place == Place::Isolated => in_scope(facts),
        // The restore point is as good without isolation, while someone is there to use it. Only
        // the chat's yes in Automatic was about that, not one for the tool in another mode.
        Effect::Delete { restorable: true }
            if (facts.place, facts.mode) == (Place::Host, Mode::Auto)
                && held.folder
                && facts.presence == Presence::Watching =>
        {
            on_host(facts)
        }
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
            Place::Host => on_host(facts),
        },
    }
}

/// Work that nothing isolates. In Automatic one yes covers the chat, in a folder the person gave
/// it; where the command chose to leave an isolation, only "Always allow" does. The other modes ask
/// about each call there anyway, so nothing more is asked. A yes from before the chat read content
/// from outside asks once more about the next command, whatever it is.
fn on_host(facts: &Facts) -> Verdict {
    let edits = facts.mode == Mode::AcceptEdits && facts.edits_files();
    let reason = if facts.edits_files() {
        Reason::NoIsolation
    } else {
        Reason::OnComputer
    };
    let verdict = match (facts.held.folder, facts.mode) {
        _ if facts.held.without_isolation || edits => in_scope(facts),
        (false, _) => ask(reason, Keep::Never),
        (true, Mode::Auto) if facts.leaves => ask(reason, Keep::OnComputer),
        (true, Mode::Auto) => ask(reason, Keep::WithoutIsolation),
        (true, _) => in_scope(facts),
    };
    match verdict {
        Verdict::Run if facts.read_outside && !facts.edits_files() => {
            ask(Reason::ReadOutside, Keep::ReadOutside)
        }
        verdict => verdict,
    }
}

/// A reversible or contained call, where only the approval mode is left to ask.
fn in_scope(facts: &Facts) -> Verdict {
    let edit = facts.edits_files();
    let command = facts.task && facts.place == Place::Isolated && !edit;
    let kept = facts.held.tool || (command && facts.held.commands);
    match facts.mode {
        Mode::Plan => Verdict::Refuse(Refusal::Plan),
        Mode::Auto => Verdict::Run,
        Mode::AcceptEdits if edit => Verdict::Run,
        _ if kept || matches!(facts.place, Place::Machine { .. }) => Verdict::Run,
        _ if command => ask(Reason::Mode, Keep::Commands),
        _ => ask(Reason::Mode, Keep::Tool),
    }
}

/// Whether a yes given to `asked` still covers the call, decided again (`now`) just before it is
/// sent: the facts may have changed while the card waited. A card answers only its own question,
/// and what a yes to it could keep is part of the question: the folder it named may be gone.
pub fn still_covered(asked: Verdict, now: Verdict) -> bool {
    now == Verdict::Run || (matches!(now, Verdict::Ask { .. }) && now == asked)
}

#[cfg(test)]
mod tests;
