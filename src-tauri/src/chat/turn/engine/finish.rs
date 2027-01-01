//! What a turn does with a reply that calls no tool (change `harness-uplift-1`): the decision is
//! the kernel's ([`cortex_kernel::finish`]); here is what the model is told, and how it reaches
//! the next request.
//!
//! - An empty reply, or one that only announces its next step, gets a note with the next
//!   request and is not kept as the answer. The note is not saved: once the model goes on, the
//!   history reads as if it had made the call at once.
//! - In a run nobody watches, the first reply that claims the work is done is answered with one
//!   check, saved in the conversation so it stays in view while the model works through it:
//!   the task again, what to hold against it, and the state of git.
//! - A coding turn is told, as a fact, when file changes pile up with no test run
//!   ([`cortex_kernel::verify`]): while it works, in the check, and once more when a run
//!   nobody watches gives its summary with changes no test has seen.
//! - A coding turn that leaves the folder as it was is asked about it once: where nobody watches,
//!   whatever it said; in a chat, only when it says that it changed something. A question there
//!   has one answer (change `one-answer-per-question`).

use super::steps::TurnSteps;
use super::*;
use cortex_kernel::finish::Verdict;
use cortex_kernel::verify::{TestWatch, Untested};

/// Changed files listed in the check.
const GIT_LINES: usize = 20;
/// Characters of the task repeated in the check; a longer one is pointed at instead.
const TASK_CHARS: usize = 8_000;

const EMPTY_DIFF: &str = "No changes detected. Complete the requested edits in this checkout and verify them, or explain why no change is needed. Respect all approval decisions.";

/// What the model is told when it says that it changed something and the folder is as it was.
const NOTHING_CHANGED: &str = "Your last reply says that something was changed, but no file in this folder changed and nothing was committed since the user's message. If the user asked for that change, make it now with the tools. If not, or if you spoke of earlier work, say in one sentence, in the user's language, what is true. Do not repeat the rest of your reply.";

fn justified(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    [
        "no change needed",
        "no changes needed",
        "no change is needed",
        "no changes are needed",
        "no changes required",
        "no changes are required",
    ]
    .iter()
    .any(|phrase| {
        text.split_once(phrase).is_some_and(|(before, after)| {
            before
                .chars()
                .chain(after.chars())
                .any(char::is_alphanumeric)
        })
    })
}

/// What the model is told after an empty reply: worded differently each time, since the same
/// request tends to get the same reply (a benchmark run answered one note with four empty
/// replies in a row).
const EMPTY: [&str; 3] = [
    "Your last reply was empty: no text and no tool call, so nothing happened. The work is not \
     finished. Go on now: call the next tool. Only if everything asked is done and checked, \
     reply with your final summary instead.",
    "Your reply was empty again. Write one sentence saying what the next step is, and make \
     that tool call in the same reply.",
    "Still no text and no tool call arrived. Read the last tool result above, decide the next \
     step, and call a tool now. If the task cannot go on, reply with a summary that says why.",
];

const ANNOUNCED: [&str; 2] = [
    "Your last reply announced a step but called no tool, so nothing ran. Make that tool call \
     now. Only if everything asked is done and checked, reply with your final summary instead.",
    "Again a step was announced and no tool was called. Do not describe the step: call the \
     tool for it in this reply.",
];

const UNCLEAR: [&str; 2] = [
    "Your last reply called no tool, so the run would end here. If there is more to do, call \
     the next tool now. If the work is finished, reply with the final summary: what you \
     changed, what you checked and how, and anything left undone.",
    "The run ends at your next reply without a tool call. Either call the tool for the next \
     step, or give the final summary of the finished work.",
];

/// The `n`th note of a turn (from 0), from `texts`.
fn note(texts: &[&str], n: usize) -> String {
    format!("Reminder {}: {}", n + 1, texts[n % texts.len()])
}

/// What the check asks, before the task's own text.
const CHECK: &str =
    "[Automatic check by Cortex before this run ends. Nobody has read your reply yet.]\n\
    Go through the task below once more, one requirement at a time, and compare each with what \
    is on disk and running now:\n\
    - every file, name, path, field, format and value must be exactly as the task writes it; \
    where the task's wording and your own judgement differ, the task wins;\n\
    - every part the task lists must be there, also the parts you took for optional;\n\
    - what you built must have been run or tested since your last change to it, and used \
    once from start to end the way the task says it will be used (the same command, address, \
    input and names), with the result the task expects;\n\
    - what the task wants left running must be running now, and what it wants committed must \
    be committed.\n";

const CHECK_END: &str = "If anything is missing, different or untested, fix it now with the \
    tools and check again. When everything holds, reply with the final summary.";

/// What the model is told after a reply its output limit cut.
const CUT: &str = "Your last reply reached the limit of what \
    one reply can hold, thinking included, and was cut there. Only what you see of it above, if \
    anything, arrived, so the work is not finished. Go on now, and do not start the same reply again. \
    Think briefly, and work in parts: ";
const CUT_WITH_CANVAS: &str =
    "put anything long in a canvas and not in the message, first a small \
    version that works, then one addition in each step with `edits`.";
const CUT_PLAIN: &str = "keep each reply short, and go on where the text above stops.";

/// Counts a call that ran, of the tool `name`, for the turn's tests: a file tool that writes
/// changed a file, a `command` may have run the tests. A failed call changed nothing; a failed
/// command still ran.
pub(super) fn watch_call(
    tests: &mut TestWatch,
    name: &str,
    command: Option<&str>,
    offered: &[ChatTool],
    failed: bool,
) {
    let tool = offered.iter().find(|tool| tool.name == name);
    match tool.and_then(|tool| tool.connector_id.as_deref()) {
        Some("filesystem") if !failed && tool.is_some_and(|tool| !tool.read_only) => {
            tests.changed()
        }
        Some("bash") => tests.ran(command.unwrap_or_default()),
        _ if name == crate::chat::terminal::START => tests.ran(command.unwrap_or_default()),
        _ => {}
    }
}

/// "6 file changes since the tests last ran", as a fact for the model.
fn untested_words(untested: Untested) -> String {
    match untested {
        Untested::Never(n) => format!("{n} file change(s) so far and no test has run yet"),
        Untested::Since(n) => format!("{n} file change(s) since the tests last ran"),
    }
}

/// What the model is told while it works, every few changes without a test run.
fn tests_reminder(untested: Untested, command: &str) -> String {
    format!(
        "{}. Run `{command}` now (one package, file or \
         test of it is faster), so that a mistake is found while it is small; then go on.",
        untested_words(untested)
    )
}

/// What the model is told when its summary comes with changes no test has seen.
fn tests_gate(untested: Untested, command: &str) -> String {
    format!(
        "The run would end here, with {}. Run \
         `{command}` now (or the part of it your changes touch) and the tests you added, fix \
         what your changes broke, and then give the final summary. If the tests cannot run \
         here, say why in the summary.",
        untested_words(untested)
    )
}

/// The check a run nobody watches gets before it ends: what to confirm, the state of git in
/// `workdir`, where the tests stand (`untested`, with the project's test command), and `task`
/// again (the request this turn answers).
pub(super) fn check_note(
    task: &str,
    workdir: Option<&std::path::Path>,
    untested: Option<(Untested, String)>,
) -> String {
    let mut note = String::from(CHECK);
    if let Some((untested, command)) = untested {
        note.push_str(&format!(
            "Tests: {}. Run `{command}` (or the part of it your changes touch) and the tests \
             you added before the summary.\n",
            untested_words(untested)
        ));
    }
    // What a developer looks at before calling it done: which files the work touched.
    if let Some(changes) = workdir.and_then(crate::chat::code::uncommitted) {
        if changes.is_empty() {
            note.push_str("Git: nothing is uncommitted.\n");
        } else {
            note.push_str(&format!(
                "Git: {} changed or new file(s) are not committed:\n",
                changes.len()
            ));
            for line in changes.iter().take(GIT_LINES) {
                note.push_str(&format!("  {line}\n"));
            }
            if changes.len() > GIT_LINES {
                note.push_str(&format!("  … and {} more\n", changes.len() - GIT_LINES));
            }
        }
    }
    note.push_str(CHECK_END);
    if task.chars().count() <= TASK_CHARS {
        note.push_str(&format!("\n\nThe task:\n{}", task.trim()));
    } else {
        note.push_str("\n\nThe task is the first message of this conversation; read it again.");
    }
    note
}

/// How a turn tries a failed model call again: more times where nobody is there to press
/// Continue, and there also after part of the reply streamed, though no oftener than elsewhere.
/// Nobody watched that part, and the answer is built from the finished reply alone; in a chat the
/// person saw it, so the turn ends with the error.
pub(super) struct Retries {
    attempts: u32,
    after_a_part: bool,
    /// Whether the turn would lose finished steps by failing now. It then also tries again after
    /// part of the reply streamed (the window takes those words back) and, once the attempts are
    /// over, waits for the service ([`super::outage`]).
    pub(super) work_done: bool,
}

impl Retries {
    /// Whether the failure `error` may pass on another attempt. As the provider's error says;
    /// and where nobody is there to press Continue, also every failure that is not a refusal
    /// or a request the provider rejected (a 4xx): a gateway that answers "Model is not
    /// available" inside a stream it opened with 200 ended a benchmark run after twelve
    /// minutes of work, and the next call would have passed.
    pub(super) fn worth_a_try(&self, error: &rig_core::ProviderError) -> bool {
        use rig_core::ProviderError as E;
        // An empty account does not fill in a few seconds, whatever status it answered with.
        if cortex_kernel::provider_error::is_out_of_credit(&error.to_string()) {
            return false;
        }
        if error.is_retryable() {
            return true;
        }
        self.after_a_part
            && match error {
                E::ProviderResponse(response) => {
                    !response.refusal && response.status.is_none_or(|s| !s.is_client_error())
                }
                E::Provider(_) | E::Response(_) | E::Json(_) | E::Http(_) => true,
                _ => false,
            }
    }

    /// How many times a call nobody answers is made in all, before any long wait.
    pub(super) fn attempts(&self) -> u32 {
        self.attempts
    }

    /// Whether a call that broke off after the person saw part of the reply may be made again, by
    /// this model or the backup ([`super::retry::FailedCalls`] says how often).
    pub(super) fn restarts(&self) -> bool {
        self.after_a_part || self.work_done
    }
}

/// Keeps with the chat how its turn ended without an answer: the user stopped it, or the message
/// of its failure. The chat says it once it is opened again.
pub(super) fn keep_end(host: &dyn Host, id: &str, how: store::Unanswered) {
    let Ok(dir) = host.config_dir() else { return };
    if let Err(e) = store::update_conversation(&dir, id, |chat| chat.turn_ended(how)) {
        warn!("could not keep how the turn ended: {e}");
    }
}

/// Whether the conversation has tool results after the last thing the person wrote.
fn steps_since_question(conversation: &Conversation) -> bool {
    use rig_core::completion::message::UserContent;
    let from_person = conversation.messages.iter().rev().find_map(|m| match m {
        // Continue asks for the rest of the same answer.
        Message::User { content }
            if matches!(content.iter().next(), Some(UserContent::Text(t)) if t.text == store::NUDGE) =>
        {
            None
        }
        Message::User { content } => Some(
            !content
                .iter()
                .any(|c| matches!(c, UserContent::ToolResult(_))),
        ),
        _ => None,
    });
    from_person == Some(false)
}

/// Whether `tool` makes something that is not a file of the folder: a canvas, an image, or a
/// change in a connected service. A reply that says so claims nothing the folder should show.
pub(super) fn makes_elsewhere(tool: &str, offered: &[ChatTool]) -> bool {
    let connected = |t: &ChatTool| {
        let own = matches!(
            t.connector_id.as_deref(),
            None | Some("filesystem" | "bash")
        );
        t.name == tool && !t.read_only && !own
    };
    [builtins::CANVAS, crate::chat::media::GENERATE_IMAGE].contains(&tool)
        || offered.iter().any(connected)
}

fn called_a_tool(message: &Message) -> bool {
    use rig_core::completion::message::AssistantContent;
    matches!(message, Message::Assistant(reply)
        if reply.content.iter().any(|c| matches!(c, AssistantContent::ToolCall(_))))
}

/// Whether the repository of `dir` is where the turn found it: at `base`, with nothing new.
fn unchanged(dir: &std::path::Path, base: &str) -> bool {
    crate::chat::code::head(dir).as_deref() == Some(base)
        && crate::chat::code::uncommitted(dir).is_some_and(|files| files.is_empty())
}

/// Gives a conversation whose first reply failed a name in the sidebar.
pub(super) fn name_unanswered(host: &dyn Host, id: &str) {
    let Ok(dir) = host.config_dir() else { return };
    let saved = store::update_conversation(&dir, id, |chat| {
        let unnamed = chat.title.is_empty() && !chat.messages.is_empty();
        if unnamed {
            chat.title = fallback_title(chat);
        }
        unnamed
    });
    if let Ok(Some(chat)) = saved {
        host.emit(ChatEvent::Title {
            conversation_id: id.into(),
            title: chat.title,
        });
    }
}

impl TurnSteps<'_> {
    /// How this turn tries a failed model call again.
    pub(super) fn retries(&self) -> Retries {
        let work_done = self.work_done();
        match self.request.unwatched {
            Some(_) => Retries {
                attempts: UNWATCHED_ATTEMPTS,
                after_a_part: true,
                work_done,
            },
            None => Retries {
                attempts: MAX_ATTEMPTS,
                after_a_part: false,
                work_done,
            },
        }
    }

    /// Whether failing now would lose steps: the turn ran a tool, goes on from one that did, or
    /// is a `delegate` worker's, whose parent has at least the step that started it.
    fn work_done(&self) -> bool {
        self.used_tools
            || self.host.parent_scope().is_some()
            || (self.request.resume && steps_since_question(&self.conversation))
    }

    /// The project's test command, where this turn says how its changes stand against the
    /// tests: a coding session, unless the run leaves the support out.
    fn tests_command(&self) -> Option<String> {
        if self.request.is_without(WITHOUT_TEST_GATE) {
            return None;
        }
        let workdir = self.conversation.workdir.as_deref()?;
        crate::chat::code::tests_command(std::path::Path::new(workdir))
    }

    /// Has the next request end with `text` as a note of the app's, after any that wait.
    pub(super) fn tell(&mut self, text: String) {
        self.note = Some(match self.note.take() {
            Some(waiting) => format!("{waiting}\n\n{text}"),
            None => text,
        });
    }

    /// After a step's tool calls: every few file changes without a test run, the next request
    /// says so.
    pub(super) fn remind_of_tests(&mut self) {
        let Some(command) = self.tests_command() else {
            return;
        };
        if let Some(untested) = self.tests.reminder_due() {
            info!("chat turn: reminded of the tests ({untested:?})");
            self.tell(tests_reminder(untested, &command));
        }
    }

    /// After a reply with no tool call that the model's output limit cut: the turn goes
    /// on, a few times, with a note that says so. `true` when it does. The part that arrived is
    /// kept, since the person saw it. When the times are used up the chat says so, since half an
    /// answer looks like a whole one.
    pub(super) fn go_on_after_cut(&mut self, last: bool, replied: bool) -> bool {
        // The limit that ends the turn here has its own line in the chat.
        if last || self.halted() {
            return false;
        }
        if !self.finish.cut() {
            let ui_text = crate::chat::ui_language::shown_text(&self.config_dir);
            let text = ui_text("The answer is incomplete: it was cut several times at the longest reply this model can give. Ask for one part at a time.");
            limits::note(self.host, self.id, &mut self.conversation, text);
            return false;
        }
        info!("chat turn: a reply was cut at the output limit; the turn goes on");
        let text = self.conversation.messages.last().map(context::message_text);
        if replied && text.is_some_and(|text| text.trim().is_empty()) {
            self.drop_reply();
        }
        let canvas = self.offered.iter().any(|t| t.name == builtins::CANVAS);
        if canvas {
            self.offer_canvas();
        }
        let how = if canvas { CUT_WITH_CANVAS } else { CUT_PLAIN };
        self.note = Some(format!("{CUT}{how}"));
        self.go_on = true;
        true
    }

    /// Has the next request send the `canvas` tool, which a lean one leaves to be looked for: a
    /// note is about to name it.
    pub(super) fn offer_canvas(&mut self) {
        let loaded = &mut self.conversation.loaded_tools;
        if !loaded.iter().any(|name| name == builtins::CANVAS) {
            loaded.push(builtins::CANVAS.into());
        }
    }

    /// Takes back the reply just saved: an empty assistant message is not kept, since some
    /// providers refuse one.
    pub(super) fn drop_reply(&mut self) {
        self.conversation.messages.pop();
        let len = self.conversation.messages.len();
        self.conversation.thought.retain(|(i, _)| *i < len);
        self.conversation.times.retain(|(i, _)| *i < len);
        self.conversation.drafts.retain(|(i, _)| *i < len);
    }

    /// The turn goes on after the reply just made: once it answers again, that reply is an earlier
    /// version of the answer, which may say what no longer holds.
    pub(super) fn answers_again(&mut self) {
        let Some(at) = self.conversation.messages.len().checked_sub(1) else {
            return;
        };
        if !self.conversation.drafts.iter().any(|(i, _)| *i == at) {
            self.conversation.drafts.push((at, ()));
        }
    }

    /// Whether `text`, in a chat somebody reads, claims a change that the folder will not show:
    /// not what a worker or a background command is still doing, nor the answer to a question
    /// about what earlier replies changed.
    fn says_what_is_not_there(&self, text: &str) -> bool {
        let about_earlier_work = || {
            let messages = &self.conversation.messages;
            store::last_prompt(&self.conversation).is_some_and(|asked| {
                context::message_text(&messages[asked]).contains(['?', '؟'])
                    && messages[..asked].iter().any(called_a_tool)
            })
        };
        (!self.used_tools || self.evidence.direct_work)
            && cortex_kernel::claims::claims_a_change(text)
            && !about_earlier_work()
    }

    /// Reads the reply just made, which called no tool, and has the turn go on when it is not
    /// the answer: with a note for the next request, or with the check added to the
    /// conversation. `replied`: the reply was saved as the conversation's last message (an
    /// empty one may leave none). Only where work is done with tools and can stop halfway, a
    /// coding session or a run nobody watches; a chat's reply is its answer, and so is the
    /// `last` step's.
    pub(super) fn judge_reply(&mut self, last: bool, replied: bool) {
        let works = self.conversation.workdir.is_some() || self.request.unwatched.is_some();
        if last || !works {
            return;
        }
        let text = match self.conversation.messages.last() {
            Some(message) if replied => context::message_text(message),
            _ => String::new(),
        };
        // Almost out of time: a reply that says something is the answer, with no further check.
        if self.closing() && !text.trim().is_empty() {
            return;
        }
        let given = self.finish.nudges();
        let verdict = self.finish.judge(&text, self.used_tools);
        let texts: &[&str] = match verdict {
            Verdict::Accept => {
                if let (Some(base), Some(dir)) =
                    (self.base.take(), self.conversation.workdir.as_deref())
                {
                    let dir = std::path::Path::new(dir);
                    let ask = match self.request.unwatched {
                        Some(_) => (!justified(&text)).then_some(EMPTY_DIFF),
                        None => self
                            .says_what_is_not_there(&text)
                            .then_some(NOTHING_CHANGED),
                    };
                    if let Some(ask) = ask.filter(|_| unchanged(dir, &base)) {
                        self.note = Some(ask.into());
                        self.go_on = true;
                        return;
                    }
                }
                // The summary of a run nobody watches, with changes no test has seen: once.
                let command = self.request.unwatched.and(self.tests_command());
                if let Some(command) = command {
                    if let Some(untested) = self.tests.gate_due() {
                        info!("chat turn: the summary came before the tests ({untested:?})");
                        self.note = Some(tests_gate(untested, &command));
                        self.go_on = true;
                    }
                }
                return;
            }
            Verdict::Empty => {
                if replied {
                    self.drop_reply();
                }
                &EMPTY
            }
            Verdict::Announced => &ANNOUNCED,
            Verdict::Unclear => &UNCLEAR,
            Verdict::Check => {
                let task = store::last_prompt(&self.conversation)
                    .and_then(|i| self.conversation.messages.get(i))
                    .map(context::message_text)
                    .unwrap_or_default();
                let workdir = self.conversation.workdir.clone();
                let untested = self.tests.untested().zip(self.tests_command());
                let check = check_note(
                    &task,
                    workdir.as_deref().map(std::path::Path::new),
                    untested,
                );
                self.conversation.messages.push(Message::user(check));
                self.go_on = true;
                info!("chat turn: the run checks its work before it ends");
                return;
            }
        };
        info!("chat turn: a reply with no tool call was not the answer ({verdict:?})");
        self.note = Some(note(texts, given));
        self.go_on = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_check_repeats_the_task_and_says_what_git_holds() {
        let dir = tempfile::tempdir().unwrap();
        let note = check_note(
            "Create /app/kv.proto with a `value` field.",
            Some(dir.path()),
            None,
        );
        assert!(note.starts_with("[Automatic check"));
        assert!(note.contains("exactly as the task writes it"));
        assert!(note.ends_with("The task:\nCreate /app/kv.proto with a `value` field."));
        assert!(!note.contains("Git:"), "not a repository: {note}");
        let git = |args: &[&str]| {
            assert!(cortex_machines::task_shell::host_git_at(dir.path())
                .args(args)
                .status()
                .unwrap()
                .success())
        };
        git(&["init", "-q"]);
        assert!(check_note("t", Some(dir.path()), None).contains("Git: nothing is uncommitted."));
        std::fs::write(dir.path().join("a.txt"), "a").unwrap();
        assert!(check_note("t", Some(dir.path()), None)
            .contains("Git: 1 changed or new file(s) are not committed:\n  ?? a.txt\n"));
        // A very long task is pointed at, not repeated.
        let long = "x".repeat(TASK_CHARS + 1);
        assert!(check_note(&long, None, None).ends_with("read it again."));
        // Where the tests stand is said as a fact, with the command.
        let untested = Some((Untested::Since(3), "go test ./...".to_string()));
        let note = check_note("t", None, untested);
        assert!(
            note.contains("Tests: 3 file change(s) since the tests last ran. Run `go test ./...`"),
            "{note}"
        );
        assert!(tests_reminder(Untested::Never(6), "pytest")
            .contains("6 file change(s) so far and no test has run yet. Run `pytest` now"));
    }

    #[test]
    fn file_changes_and_test_runs_are_counted_from_the_calls() {
        let tool = |name: &str, connector: &str, read_only: bool| ChatTool {
            name: name.into(),
            description: String::new(),
            parameters: serde_json::json!({ "type": "object" }),
            connector_id: Some(connector.into()),
            tool_name: name.into(),
            read_only,
        };
        let offered = [
            tool("filesystem__fs_read", "filesystem", true),
            tool("filesystem__fs_edit", "filesystem", false),
            tool("bash__run", "bash", false),
        ];
        let mut tests = TestWatch::default();
        watch_call(&mut tests, "filesystem__fs_read", None, &offered, false);
        watch_call(&mut tests, "filesystem__fs_edit", None, &offered, true);
        assert_eq!(
            tests.untested(),
            None,
            "a read and a failed edit change nothing"
        );
        watch_call(&mut tests, "filesystem__fs_edit", None, &offered, false);
        watch_call(
            &mut tests,
            "bash__run",
            Some("go build ./..."),
            &offered,
            false,
        );
        assert_eq!(tests.untested(), Some(Untested::Never(1)));
        // A test run that fails is still a test run.
        watch_call(
            &mut tests,
            "bash__run",
            Some("go test ./..."),
            &offered,
            true,
        );
        assert_eq!(tests.untested(), None);
        watch_call(&mut tests, "filesystem__fs_edit", None, &offered, false);
        assert_eq!(tests.untested(), Some(Untested::Since(1)));
        let start = crate::chat::terminal::START;
        watch_call(&mut tests, start, Some("npm test"), &offered, false);
        assert_eq!(tests.untested(), None);
    }
}
