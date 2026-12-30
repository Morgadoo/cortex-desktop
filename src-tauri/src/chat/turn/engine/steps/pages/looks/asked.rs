//! The app held against the request before the turn ends, by a reader who saw none of the work.
//!
//! The model that made the app compares it with the request itself, and then its answer ended the
//! turn, also when that answer said that a part was not made: one measured run handed over one
//! room of the three it was asked for, and said so. Here the same model reads only the request,
//! what the last trials showed and the answer. A part that is missing is built. A condition that
//! the request sets for being ready, and that no trial has shown, is tried once. What was only not
//! tested is no reason to go on: every app has some of it.
//!
//! It is one short call for an app the turn made. It ends when nothing is missing, when the app
//! did not change since the last reading, after [`READINGS`], or once the added work cost as much
//! as the turn had cost before it.

use super::*;

/// What the reader is asked; its lists are [`Found`].
const PROMPT: &str = include_str!("asked.txt");
/// Times the app is read against the request in one turn.
const READINGS: usize = 3;
/// How long one reading may take.
const READING: Duration = Duration::from_secs(90);
/// Room for a model that thinks first.
const REPLY_TOKENS: u64 = 6_000;
/// The trials the reader is shown, the newest ones, and how much of each.
const REPORTS: usize = 3;
const REPORT_CHARS: usize = 5_000;
/// Of the answer, shown to the reader.
const ANSWER_CHARS: usize = 8_000;
/// What is taken of each list, and of each line in it.
const LINES: usize = 6;
const LINE_CHARS: usize = 160;

/// What follows a reading that found parts missing.
const MISSING: &str = "You are not done yet. A reader who saw only the request, your last trials and your answer \
    finds these parts of the request missing:\n{lines}\n\nThe reader may be wrong: where a part is there, show it \
    with `canvas` `try`. Build each part that is missing with `edits`, one part at a time, and use `try` on it the \
    way a person would. Do not leave a part out or make it smaller to be done sooner. Then give your final answer: \
    what the app does and how to use it, with no word about this check. If a part cannot be made, say which and why.";
/// What follows a reading that found only conditions no trial has shown.
const UNPROVEN: &str = "The request says itself when the work is ready, and no trial has shown this yet:\n{lines}\n\n\
    Show it with `canvas` `try`, the way a person gets there: with the keys, the clicks and the mouse they have. Do \
    not set a position, a score, a level or any other state with `run`; read with it. Where one trial is too short \
    for the whole way, show it part by part, and use `run` only to get to where a part begins. Mend with `edits` what \
    turns out not to work, and try it again. Then give your final answer: what the app does and how to use it, with \
    no word about this check, and in one line what you could not show.";

/// What the reader found.
#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Found {
    missing: Vec<String>,
    unproven: Vec<String>,
}

impl Found {
    /// The reader's reply; `None` when it is not the JSON it was asked for.
    fn read(reply: &str) -> Option<Self> {
        let json = reply.get(reply.find('{')?..=reply.rfind('}')?)?;
        let found: Self = serde_json::from_str(json).ok()?;
        Some(Self {
            missing: lines(found.missing),
            unproven: lines(found.unproven),
        })
    }
}

/// The lines of a list worth reading, each on one line.
fn lines(list: Vec<String>) -> Vec<String> {
    let one = |line: String| {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        crate::support::text::clip(line, LINE_CHARS)
    };
    let list = list.into_iter().map(one).filter(|line| !line.is_empty());
    list.take(LINES).collect()
}

/// What the turn knows about its readings.
#[derive(Default)]
pub(super) struct Readings {
    /// What the last trials showed, the newest at the end.
    reports: std::collections::VecDeque<String>,
    made: usize,
    /// The version of the app that was read last.
    version: u64,
    /// What the turn had taken and spent before the first reading.
    before: Option<(Duration, f64)>,
    /// The conditions no trial had shown were tried.
    tried: bool,
}

/// What a reading leads to.
#[derive(Debug, PartialEq)]
enum After {
    Build,
    Try,
    /// The turn ends, with parts still missing.
    Tell,
    End,
}

impl Readings {
    pub(super) fn trial(&mut self, report: &str) {
        if self.reports.len() == REPORTS {
            self.reports.pop_front();
        }
        let report = crate::support::text::clip(report, REPORT_CHARS);
        self.reports.push_back(report);
    }

    /// Whether the app at `version` is read once more. `so_far`: what the turn took and spent.
    fn due(&mut self, version: u64, so_far: (Duration, f64)) -> bool {
        let (took, spent) = *self.before.get_or_insert(so_far);
        // By the money, and by the time where the model costs nothing.
        let paid = if spent > 0.0 {
            so_far.1 >= spent * 2.0
        } else {
            so_far.0 > took * 2
        };
        let first = self.made == 0;
        first || (self.made < READINGS && self.version != version && !paid)
    }

    /// Takes in what a reading of `version` found.
    fn after(&mut self, version: u64, found: &Found) -> After {
        self.made += 1;
        self.version = version;
        match (found.missing.is_empty(), found.unproven.is_empty()) {
            (false, _) if self.made < READINGS => After::Build,
            (false, _) => After::Tell,
            (true, false) if !self.tried && self.made < READINGS => {
                self.tried = true;
                After::Try
            }
            _ => After::End,
        }
    }
}

impl TurnSteps<'_> {
    /// Before the turn ends with an answer about an app it made: has the app read against the
    /// request, and has the turn go on with what is missing.
    pub(in crate::chat::turn::engine) async fn hold_against_request(&mut self) {
        let looks = &self.pages.looks;
        if !looks.made
            || looks.rounds == 0
            || self.request.unwatched.is_some()
            || self.closing()
            || self.host.chat_state().has_steering(self.id)
        {
            return;
        }
        let version = looks.version;
        let so_far = self.budget.so_far(self.conversation.usage.charged());
        if !self.pages.looks.readings.due(version, so_far) {
            return;
        }
        let Some(found) = self.read_against_request().await else {
            return;
        };
        let after = self.pages.looks.readings.after(version, &found);
        info!(
            "chat turn: the app was read against the request: {} missing, {} not shown, {after:?}",
            found.missing.len(),
            found.unproven.len()
        );
        let ui_text = crate::chat::ui_language::shown_text(&self.config_dir);
        let (said, told, lines) = match after {
            After::Build => (
                ui_text("Still missing: {0}. Cortex goes on with it."),
                MISSING,
                &found.missing,
            ),
            After::Try => (
                ui_text("Not tried yet: {0}. Cortex tries it now."),
                UNPROVEN,
                &found.unproven,
            ),
            After::Tell => (ui_text("Still missing: {0}."), "", &found.missing),
            After::End => return,
        };
        let said = said.replace("{0}", &lines.join("; "));
        limits::note(self.host, self.id, &mut self.conversation, said);
        if after == After::Tell {
            return;
        }
        self.pages.task = Some(told.replace("{lines}", &format!("- {}", lines.join("\n- "))));
        // The work this adds has a share of its own, and is not told that the time was over.
        self.drop_finish();
        let cost = self.conversation.usage.charged();
        let (took, spent) = self.budget.so_far(cost);
        self.pages.looks.check = Some(Check {
            since: Instant::now(),
            cost,
            took,
            spent,
            finishing: None,
        });
        self.go_on = true;
    }

    /// What the reader finds; `None` when it could not be asked, was stopped or made no sense.
    async fn read_against_request(&mut self) -> Option<Found> {
        // The reply is already written: the chat says what it waits for.
        self.host.emit(ChatEvent::ToolPending {
            conversation_id: self.id.into(),
            name: "canvas_review".into(),
            lines: 0,
        });
        let mut prompt = self.question()?;
        if self.filter {
            prompt = self.redactions.redact(&prompt);
        }
        let call = CompletionRequest::new(Message::user(prompt)).max_tokens(REPLY_TOKENS);
        crate::chat::connect::record_egress(
            &self.config_dir,
            "review",
            self.id,
            Some(self.run),
            &self.model_ref,
            &call,
            Vec::new(),
        );
        let model = &self.model;
        let streamed = async {
            let mut stream = model.stream(call).ok()?;
            while stream.next().await.is_some() {}
            stream.finish().await.ok()
        };
        let reply = tokio::select! {
            _ = cancelled(&mut self.cancel) => return None,
            reply = tokio::time::timeout(READING, streamed) => reply.ok().flatten(),
        };
        let Some(mut response) = reply else {
            warn!("chat turn: the app could not be read against the request");
            return None;
        };
        let usage = &mut self.conversation.usage;
        // This call says nothing of how full the chat's own context is.
        let context = usage.context_tokens;
        usage.estimated_cost +=
            crate::chat::pricing::settle(&self.config_dir, &self.model_ref, &mut response.usage);
        usage.add(&response.usage);
        usage.context_tokens = context;
        tell_usage(self.host, &self.conversation, self.window);
        let mut text = response.text();
        if self.filter {
            text = self.redactions.restore(&text);
        }
        let found = Found::read(&text);
        if found.is_none() {
            warn!("chat turn: the reading against the request was not the JSON it was asked for");
        }
        found
    }

    /// The question, with the request, the last trials and the answer in it.
    fn question(&self) -> Option<String> {
        use crate::support::text::clip;
        let messages = &self.conversation.messages;
        let asked = messages.get(store::last_prompt(&self.conversation)?)?;
        let asked = clip(context::message_text(asked).trim(), ASKED);
        let answer = clip(context::message_text(messages.last()?).trim(), ANSWER_CHARS);
        let reports = &self.pages.looks.readings.reports;
        let shown = match reports.is_empty() {
            true => "Nothing was tested.".to_string(),
            false => Vec::from_iter(reports.iter().map(String::as_str)).join("\n\n"),
        };
        Some(filled(&asked, &shown, &answer))
    }
}

/// The question's three places filled, each once: what fills one may hold the name of another.
fn filled(asked: &str, shown: &str, answer: &str) -> String {
    let mut text = String::new();
    let mut rest = PROMPT;
    for (place, with) in [("{asked}", asked), ("{shown}", shown), ("{answer}", answer)] {
        if let Some((before, after)) = rest.split_once(place) {
            text.push_str(before);
            text.push_str(with);
            rest = after;
        }
    }
    text + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(missing: &[&str], unproven: &[&str]) -> Found {
        let list = |lines: &[&str]| lines.iter().map(|line| line.to_string()).collect();
        Found {
            missing: list(missing),
            unproven: list(unproven),
        }
    }

    #[test]
    fn the_reply_is_read_with_words_around_it_and_nothing_else_is() {
        let reply =
            "Here:\n```json\n{\"missing\":[\"rooms 2\\n and 3\",\" \"],\"untested\":[\"x\"]}\n```";
        assert_eq!(Found::read(reply), Some(found(&["rooms 2 and 3"], &[])));
        for reply in ["", "done", "}{", "{\"missing\":\"rooms\"}"] {
            assert_eq!(Found::read(reply), None, "{reply}");
        }
        let many = serde_json::json!({ "missing": vec!["x".repeat(500); 20] }).to_string();
        let many = Found::read(&many).unwrap().missing;
        assert_eq!((many.len(), many[0].len()), (LINES, LINE_CHARS));
    }

    #[test]
    fn what_fills_one_place_of_the_question_never_fills_another() {
        let asked = filled("a {answer}", "b {asked}", "c");
        assert!(asked.contains("<request>\na {answer}\n</request>"));
        assert!(asked.contains("b {asked}\n</what_the_tests_showed>"));
        assert!(asked.contains("<final_answer>\nc\n</final_answer>"));
    }

    #[test]
    fn what_is_missing_is_built_and_what_is_not_shown_is_tried_once() {
        let mut readings = Readings::default();
        let (missing, unproven) = (found(&["a"], &["b"]), found(&[], &["b"]));
        assert_eq!(readings.after(1, &missing), After::Build);
        assert_eq!(readings.after(2, &unproven), After::Try);
        assert_eq!(readings.after(3, &missing), After::Tell, "the last reading");
        let mut readings = Readings::default();
        assert_eq!(readings.after(1, &unproven), After::Try);
        assert_eq!(readings.after(2, &unproven), After::End);
        let nothing = found(&[], &[]);
        assert_eq!(Readings::default().after(1, &nothing), After::End);
    }

    #[test]
    fn it_ends_when_the_app_stays_the_same_or_the_work_has_doubled() {
        let minutes = |n: u64| Duration::from_secs(n * 60);
        let read = |before: (Duration, f64)| {
            let mut readings = Readings::default();
            assert!(readings.due(1, before));
            readings.after(1, &found(&["a"], &[]));
            readings
        };
        let mut paid = read((minutes(5), 0.1));
        assert!(!paid.due(1, (minutes(6), 0.11)), "nothing changed");
        assert!(paid.due(2, (minutes(30), 0.19)));
        assert!(!paid.due(2, (minutes(6), 0.2)));
        let mut free = read((minutes(5), 0.0));
        assert!(free.due(2, (minutes(9), 0.0)) && !free.due(2, (minutes(11), 0.0)));
    }

    #[test]
    fn only_the_last_trials_are_shown() {
        let mut readings = Readings::default();
        (0..5).for_each(|n| readings.trial(&n.to_string()));
        assert_eq!(readings.reports, ["2", "3", "4"]);
    }
}
