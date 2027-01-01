//! Every combination of the facts: the promises of `automatic-scope` hold for all of them.

use super::*;

const MODES: [Mode; 4] = [Mode::Ask, Mode::AcceptEdits, Mode::Plan, Mode::Auto];
const PRESENCES: [Presence; 3] = [Presence::Watching, Presence::Pausing, Presence::Nobody];
const PLACES: [Place; 5] = [
    Place::Isolated,
    Place::IsolatedOnline,
    Place::Machine { online: false },
    Place::Machine { online: true },
    Place::Host,
];
const EFFECTS: [Effect; 16] = [
    Effect::Read,
    Effect::Note,
    Effect::Keeps,
    Effect::Handover,
    Effect::Change { undo: false },
    Effect::Change { undo: true },
    Effect::Code,
    Effect::Delete { restorable: false },
    Effect::Delete { restorable: true },
    Effect::Outside(Outward::Send),
    Effect::Outside(Outward::Publish),
    Effect::Outside(Outward::Pay),
    Effect::Act,
    Effect::Protected("it runs as administrator"),
    Effect::Authority,
    Effect::Unknown,
];
const RAISED: [Option<Raised>; 9] = [
    None,
    Some(Raised::AskFirst),
    Some(Raised::AskMore),
    Some(Raised::Decisor),
    Some(Raised::Reviewer),
    Some(Raised::NoClearAnswer),
    Some(Raised::Stated),
    Some(Raised::NoRestorePoint(NoPoint::NoRoom)),
    Some(Raised::Repository),
];
const ALL_HELD: u8 = 1 << 7;

fn held(bits: u8) -> Held {
    let has = |i: u8| bits & (1 << i) != 0;
    Held {
        folder: has(0),
        network: has(1),
        without_isolation: has(2),
        tool: has(3),
        commands: has(4),
        act: has(5),
        act_outside: has(6),
    }
}

/// Calls `check` with every combination, and the bits its [`Held`] was made from.
fn every(mut check: impl FnMut(Facts, u8)) {
    for mode in MODES {
        for presence in PRESENCES {
            for effect in EFFECTS {
                for place in PLACES {
                    let sends = matches!(effect, Effect::Outside(Outward::Send) | Effect::Act);
                    let here = place == Place::Host || sends;
                    let flags = [(false, false), (true, false), (false, true), (true, true)];
                    for (raised, (leaves, read_outside)) in
                        RAISED.into_iter().flat_map(|r| flags.map(|f| (r, f)))
                    {
                        // Only what runs on this computer can have left an isolation. It, what
                        // sends and what acts on a website can be asked about again.
                        for bits in (0..ALL_HELD).filter(|_| here || !(leaves || read_outside)) {
                            let held = held(bits);
                            check(
                                Facts {
                                    mode,
                                    presence,
                                    effect,
                                    place,
                                    leaves,
                                    read_outside,
                                    task: place == Place::Isolated,
                                    held,
                                    raised,
                                },
                                bits,
                            );
                        }
                    }
                }
            }
        }
    }
}

/// How guarded a verdict is: a larger number never lets more through.
fn guard(verdict: Verdict) -> u8 {
    match verdict {
        Verdict::Run => 0,
        Verdict::Ask { .. } => 1,
        Verdict::Refuse(_) => 2,
    }
}

#[test]
fn a_run_nobody_watches_never_asks() {
    every(|facts, _| {
        if facts.presence == Presence::Nobody {
            assert!(!matches!(decide(&facts), Verdict::Ask { .. }), "{facts:?}");
        }
    });
}

#[test]
fn what_leaves_or_is_unknown_runs_only_with_its_own_permission() {
    every(|facts, _| {
        if decide(&facts) != Verdict::Run {
            return;
        }
        let held = facts.held;
        let unwatched = facts.presence != Presence::Watching && held.act_outside;
        let allowed = match facts.effect {
            Effect::Protected(_) | Effect::Authority => false,
            Effect::Outside(what) => what == Outward::Send && unwatched && !facts.read_outside,
            Effect::Act => {
                let said = held.act || unwatched;
                (said && !facts.read_outside) || facts.place == Place::Machine { online: false }
            }
            Effect::Unknown | Effect::Handover => held.tool,
            Effect::Keeps => {
                facts.presence == Presence::Watching || facts.mode == Mode::Auto || held.tool
            }
            Effect::Delete { restorable } => {
                let watched = facts.presence == Presence::Watching && held.without_isolation;
                restorable
                    && (facts.place == Place::Isolated || (facts.place == Place::Host && watched))
            }
            Effect::Code | Effect::Change { undo: false } if facts.place == Place::Host => {
                let edits = facts.effect != Effect::Code && facts.mode == Mode::AcceptEdits;
                let tool = held.tool && held.folder && facts.mode != Mode::Auto;
                held.without_isolation || edits || tool
            }
            Effect::Code => {
                held.network
                    || matches!(
                        facts.place,
                        Place::Isolated | Place::Machine { online: false }
                    )
            }
            _ => true,
        };
        assert!(allowed, "{facts:?}");
    });
}

/// The person's permissions can only loosen, opinions can only tighten: an unreadable grant, or
/// one taken back, never lets more through.
#[test]
fn an_opinion_or_a_lost_permission_never_loosens() {
    every(|facts, bits| {
        let now = guard(decide(&facts));
        let calm = decide(&Facts {
            raised: None,
            ..facts
        });
        assert!(now >= guard(calm), "raised: {facts:?}");
        for i in 0..7 {
            let less = Facts {
                held: held(bits & !(1 << i)),
                ..facts
            };
            assert!(guard(decide(&less)) >= now, "without {i}: {facts:?}");
        }
    });
}

#[test]
fn plan_only_reads_and_keeps_its_own_notes() {
    every(|facts, _| {
        if facts.mode == Mode::Plan && !matches!(facts.effect, Effect::Read | Effect::Note) {
            assert_eq!(decide(&facts), Verdict::Refuse(Refusal::Plan), "{facts:?}");
        }
    });
}

/// What asks every time keeps nothing, whoever answers. Only where the person let a run send by
/// itself does a yes, given knowing what it read, hold until it reads more.
#[test]
fn what_asks_every_time_keeps_nothing() {
    every(|facts, _| {
        let every_time = matches!(
            facts.effect,
            Effect::Outside(_) | Effect::Protected(_) | Effect::Authority
        );
        if let (true, Verdict::Ask { reason, keep }) = (every_time, decide(&facts)) {
            // Someone who chose to be asked each time is.
            let ahead = reason == Reason::ReadThenActs && facts.raised != Some(Raised::AskMore);
            let kept = if ahead {
                Keep::ReadOutside
            } else {
                Keep::Never
            };
            assert_eq!(keep, kept, "{facts:?} {reason:?}");
        }
    });
}

/// "Send messages and act on websites" changes the answer to those two and to nothing else, and
/// what the run read never loosens one.
#[test]
fn the_switch_to_send_covers_sending_and_websites_only() {
    every(|facts, _| {
        let off = decide(&Facts {
            held: Held {
                act_outside: false,
                ..facts.held
            },
            ..facts
        });
        let covered = matches!(facts.effect, Effect::Outside(Outward::Send) | Effect::Act);
        if !covered || facts.presence == Presence::Watching {
            assert_eq!(decide(&facts), off, "{facts:?}");
        }
        let before = decide(&Facts {
            read_outside: false,
            ..facts
        });
        assert!(guard(decide(&facts)) >= guard(before), "{facts:?}");
    });
}

/// A routine that waits asks what a chat asks, with the same reason and the same yes, save for
/// what the person let it send and do on websites. Only a delete that a restore point would put
/// back, and what lasts beyond the chat, need someone there.
#[test]
fn a_routine_that_waits_asks_what_a_chat_asks() {
    every(|facts, _| {
        if facts.presence != Presence::Pausing || facts.held.act_outside {
            return;
        }
        let chat = decide(&Facts {
            presence: Presence::Watching,
            ..facts
        });
        let restorable = Effect::Delete { restorable: true };
        if (facts.effect == restorable && facts.place == Place::Host)
            || facts.effect == Effect::Keeps
        {
            assert!(guard(decide(&facts)) >= guard(chat), "{facts:?}");
        } else {
            assert_eq!(decide(&facts), chat, "{facts:?}");
        }
    });
}

/// Saying "Always allow" to a card answers the next same call, so the person is not asked twice.
#[test]
fn what_a_card_keeps_answers_the_next_same_call() {
    every(|facts, _| {
        let Verdict::Ask { keep, reason } = decide(&facts) else {
            return;
        };
        let mut next = facts;
        match keep {
            Keep::Never => return,
            Keep::Tool => next.held.tool = true,
            Keep::Commands => next.held.commands = true,
            Keep::WithoutIsolation | Keep::OnComputer => next.held.without_isolation = true,
            Keep::ReadOutside => next.read_outside = false,
            Keep::Website => next.held.act = true,
        }
        // The app leaves the agent's "ask first" out once the chat allowed the tool.
        if next.raised == Some(Raised::AskFirst) && next.held.tool {
            next.raised = None;
        }
        let again = decide(&next);
        assert!(
            !matches!(again, Verdict::Ask { reason: same, .. } if same == reason),
            "{facts:?}"
        );
    });
}

const AUTO: Facts = Facts {
    mode: Mode::Auto,
    presence: Presence::Watching,
    effect: Effect::Code,
    place: Place::Isolated,
    leaves: false,
    read_outside: false,
    task: true,
    held: Held {
        folder: false,
        network: false,
        without_isolation: false,
        tool: false,
        commands: false,
        act: false,
        act_outside: false,
    },
    raised: None,
};

#[test]
fn automatic_works_alone_inside_the_scope() {
    for effect in [
        Effect::Read,
        Effect::Note,
        Effect::Change { undo: false },
        Effect::Code,
        Effect::Delete { restorable: true },
    ] {
        assert_eq!(decide(&Facts { effect, ..AUTO }), Verdict::Run);
    }
}

/// One yes covers edits and commands without isolation, and not a push.
#[test]
fn missing_isolation_asks_once_where_commands_are_allowed() {
    let host = Facts {
        place: Place::Host,
        ..AUTO
    };
    let elsewhere = Verdict::Ask {
        reason: Reason::OnComputer,
        keep: Keep::Never,
    };
    assert_eq!(decide(&host), elsewhere, "no folder where commands may run");
    let mut folder = host;
    folder.held.folder = true;
    let once = |reason| Verdict::Ask {
        reason,
        keep: Keep::WithoutIsolation,
    };
    assert_eq!(decide(&folder), once(Reason::OnComputer));
    let edit = Facts {
        effect: Effect::Change { undo: false },
        ..folder
    };
    assert_eq!(decide(&edit), once(Reason::NoIsolation));
    folder.held.without_isolation = true;
    assert_eq!(decide(&folder), Verdict::Run);
    folder.effect = Effect::Change { undo: false };
    assert_eq!(decide(&folder), Verdict::Run);
    folder.effect = Effect::Outside(Outward::Publish);
    assert!(matches!(decide(&folder), Verdict::Ask { .. }));
}

/// A command that leaves an isolation that is there asks for itself: a yes to it covers the chat
/// only when the person says so.
#[test]
fn leaving_the_isolation_asks_each_time_until_always_allowed() {
    let mut left = Facts {
        place: Place::Host,
        leaves: true,
        ..AUTO
    };
    left.held.folder = true;
    let this_one = Verdict::Ask {
        reason: Reason::OnComputer,
        keep: Keep::OnComputer,
    };
    assert_eq!(decide(&left), this_one);
    left.held.tool = true;
    assert_eq!(
        decide(&left),
        this_one,
        "a yes to the tool is another matter"
    );
    left.presence = Presence::Nobody;
    let refused = Verdict::Refuse(Refusal::Nobody(Reason::OnComputer));
    assert_eq!(decide(&left), refused);
    left.held.without_isolation = true;
    assert_eq!(decide(&left), Verdict::Run);
}

/// After reading content from outside the next command here asks once more, whatever let it run
/// before, and so does the next step on a website the chat was allowed, and what a run may send and
/// do on websites by itself. Edits, reading and what
/// runs isolated do not, and a routine that nobody answers is refused.
#[test]
fn reading_from_outside_asks_once_more() {
    every(|facts, _| {
        let calm = Facts {
            read_outside: false,
            ..facts
        };
        let (before, now) = (decide(&calm), decide(&facts));
        assert!(guard(now) >= guard(before), "{facts:?}");
        let command = matches!(facts.effect, Effect::Code | Effect::Delete { .. });
        // A machine that reaches no website does nothing outside itself.
        let site = facts.effect == Effect::Act && facts.place != (Place::Machine { online: false });
        let by_itself = facts.presence != Presence::Watching
            && facts.held.act_outside
            && (site || facts.effect == Effect::Outside(Outward::Send));
        // An opinion on a call that the rules let run is said beside this reason.
        let rules = decide(&Facts {
            raised: None,
            ..calm
        });
        if facts.read_outside && (command || site || by_itself) && rules == Verdict::Run {
            let why = match (by_itself, site) {
                (true, _) => Reason::ReadThenActs,
                (_, true) => Reason::ReadElsewhere,
                _ => Reason::ReadOutside,
            };
            let said = match now {
                Verdict::Refuse(Refusal::Nobody(reason)) | Verdict::Ask { reason, .. } => reason,
                _ => panic!("{facts:?}"),
            };
            assert_eq!(said, why, "{facts:?}");
        } else {
            assert_eq!(now, before, "{facts:?}");
        }
    });
    let mut allowed = Facts {
        place: Place::Host,
        read_outside: true,
        ..AUTO
    };
    (allowed.held.folder, allowed.held.without_isolation) = (true, true);
    let once_more = Verdict::Ask {
        reason: Reason::ReadOutside,
        keep: Keep::ReadOutside,
    };
    assert_eq!(decide(&allowed), once_more);
    allowed.presence = Presence::Nobody;
    let refused = Verdict::Refuse(Refusal::Nobody(Reason::ReadOutside));
    assert_eq!(decide(&allowed), refused);
    let mut site = Facts {
        effect: Effect::Act,
        place: Place::Host,
        read_outside: true,
        ..AUTO
    };
    // The first yes to a website is given knowing what the chat read.
    let first = Verdict::Ask {
        reason: Reason::Website,
        keep: Keep::Website,
    };
    assert_eq!(decide(&site), first);
    site.held.act = true;
    let once_more = Verdict::Ask {
        reason: Reason::ReadElsewhere,
        keep: Keep::ReadOutside,
    };
    assert_eq!(decide(&site), once_more);
}

/// Where the mode asks about each call, a yes says nothing about working without isolation, and
/// "Edits on its own" changes files as it says, but nothing inside the app.
#[test]
fn the_other_modes_ask_about_the_call_and_not_about_the_chat() {
    let mut host = Facts {
        mode: Mode::Ask,
        place: Place::Host,
        ..AUTO
    };
    host.held.folder = true;
    let this_tool = Verdict::Ask {
        reason: Reason::Mode,
        keep: Keep::Tool,
    };
    for effect in [Effect::Code, Effect::Change { undo: false }] {
        assert_eq!(decide(&Facts { effect, ..host }), this_tool);
    }
    host.mode = Mode::AcceptEdits;
    assert_eq!(decide(&host), this_tool);
    host.effect = Effect::Change { undo: false };
    assert_eq!(decide(&host), Verdict::Run);
    for mode in [Mode::Ask, Mode::AcceptEdits] {
        host.mode = mode;
        host.effect = Effect::Change { undo: true };
        assert!(matches!(decide(&host), Verdict::Ask { .. }), "{mode:?}");
    }
    host.mode = Mode::Auto;
    assert_eq!(decide(&host), Verdict::Run);
}

/// In Ask, one yes covers a task's sandboxed commands but not its edits.
#[test]
fn asking_keeps_the_task_s_one_yes_for_commands() {
    let mut task = Facts {
        mode: Mode::Ask,
        ..AUTO
    };
    assert_eq!(
        decide(&task),
        Verdict::Ask {
            reason: Reason::Mode,
            keep: Keep::Commands
        }
    );
    task.held.commands = true;
    assert_eq!(decide(&task), Verdict::Run);
    task.task = false;
    let elsewhere = Verdict::Ask {
        reason: Reason::Mode,
        keep: Keep::Tool,
    };
    assert_eq!(
        decide(&task),
        elsewhere,
        "code outside a task asks each time"
    );
    task.task = true;
    task.effect = Effect::Change { undo: false };
    assert!(matches!(decide(&task), Verdict::Ask { .. }));
    task.mode = Mode::AcceptEdits;
    assert_eq!(decide(&task), Verdict::Run);
}

#[test]
fn a_yes_covers_the_question_it_answered_and_no_other() {
    let on_host = |folder| {
        decide(&Facts {
            place: Place::Host,
            held: Held {
                folder,
                ..AUTO.held
            },
            ..AUTO
        })
    };
    let asked = on_host(true);
    assert!(still_covered(asked, asked));
    assert!(!still_covered(asked, on_host(false)));
    assert!(still_covered(asked, Verdict::Run));
    let left_the_folder = decide(&Facts {
        effect: Effect::Protected("it changes files outside the Code folder"),
        ..AUTO
    });
    assert!(!still_covered(asked, left_the_folder));
    assert!(!still_covered(asked, Verdict::Refuse(Refusal::Plan)));
}
