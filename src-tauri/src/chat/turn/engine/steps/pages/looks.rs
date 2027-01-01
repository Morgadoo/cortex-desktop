//! The app a turn made, opened out of sight before the turn ends.
//!
//! The person already has the app: its card is in the chat from the moment it was saved. What the
//! model reads then is what the app shows, with the request word for word, and it goes on once:
//! errors first, then what the person would miss most. After its changes the engine opens the app
//! again by itself, which costs no reply. Only an error earns another round, and a version that
//! opens worse than the one before it does not stay.
//!
//! It ends when the model has nothing left to mend, and has an end of its own: after five minutes
//! or half of what the app had cost, whichever comes later, the model is told to begin nothing new
//! and to finish the mend whose cause it knows. A few replies or three minutes later it gets no
//! more tools. Its answer is then held against the request once more ([`asked`]).

use std::time::Duration;

use tokio::time::Instant;

use super::*;

mod asked;

/// What follows the first look at an app the turn made. It names no kind of app: the request does.
const COMPARE: &str = "Before you finish: above is how your app opens for the user, who has it already. Nothing in it \
    was used yet. What they asked for, word for word:\n\n{asked}\n\n1. Errors first. Use the app with `canvas` `try`: \
    start it, then use every control that your answer names, one step for each. Is each thing the answer names in \
    the app, and does it do what the answer says? Read what should move by itself twice, some seconds apart, and \
    where the app has an end, bring it about. Fix with `edits` what fails or is missing, and what the pictures show \
    to be wrong or hard to read. 2. Then the largest gap. Hold the app against the words above: what would the person \
    who wrote them miss first? Think of what they expect of such a thing without having said it. Write that gap in \
    one line, and close it with `edits`. 3. Use `try` on what you changed. Then give your final answer: what the app \
    does and how to use it, with no word about this check.";
/// What follows a look that found an error after the model's changes.
const AGAIN: &str = "Above is how the app opens now, after your changes. Fix what fails, with `edits`, and nothing \
    else. Then give your final answer: what the app does and how to use it, with no word about this check.";
/// What the model is told when the check had its share.
const FINISH: &str = "This check has had its time: look for nothing more, and add nothing new to the app. Where you \
    have found the cause of something that fails, finish that mend with `edits` and use `try` on it once. Then give \
    your final answer: what the app does and how to use it, and in one line what you know to be missing or to fail.";
/// What the model is told, once, of a fault that its last trial showed.
const MEND: &str = "Your last trial of the app showed this, and the app was not changed since:\n{faults}\n\nDo not \
    hand it over like this. Find the cause, mend it with `edits` and use `try` on it once. Then give your final \
    answer: what the app does and how to use it, with no word about this check. If it cannot be mended, say in the \
    answer what fails and when.";
/// What the model is told with the request that offers no tools.
const OVER: &str = "\n\nThe time to check the app is over. Give your final answer now: what the app does and how to \
    use it, and in one line what you know to be missing or to fail. No tool runs now: the earlier calls appear as \
    \"[called tool ...]\" text only for this request, so never write one yourself.";
/// The least time the model has for the app after it was first shown it.
const LEAST: Duration = Duration::from_secs(5 * 60);
/// Replies left after [`FINISH`]: to finish a mend whose cause is known, to try it, and to answer.
const TO_FINISH: usize = 3;
/// The time left for them.
const MENDING: Duration = Duration::from_secs(3 * 60);
/// Times the model is shown the app: once to compare it, and once more when it opens with an error.
const ROUNDS: usize = 2;
/// Of the request, quoted in the question.
const ASKED: usize = 4_000;

/// What a turn knows about the app it made or changed last.
#[derive(Default)]
pub(in crate::chat::turn::engine) struct Looks {
    app: Option<String>,
    /// The turn made it, and did not only change it.
    made: bool,
    /// Its newest version.
    version: u64,
    /// The newest version whose opening was seen, and what was wrong as it opened.
    opened: u64,
    faults: Vec<String>,
    /// The version that opened best, and what was wrong as it opened.
    best: Option<(u64, Vec<String>)>,
    /// What went wrong when its newest version was last used, and whether the model was told of
    /// such a fault in this turn. What is wrong as it opens has a round of its own.
    known: Vec<String>,
    told: bool,
    /// Times the model was shown it.
    rounds: usize,
    check: Option<Check>,
    readings: asked::Readings,
}

/// The check of an app, from the moment the model was first shown it.
#[derive(Clone, Copy)]
struct Check {
    since: Instant,
    /// The conversation's cost then.
    cost: f64,
    /// What the turn had spent on the app by then, in time and in US dollars.
    took: Duration,
    spent: f64,
    /// Once the model was told to finish: when, and the replies left to it.
    finishing: Option<(Instant, usize)>,
}

impl Check {
    /// Whether it had five minutes and half of what the app cost: of its price, or of its time
    /// where the model costs nothing.
    fn had_its_share(&self, cost_now: f64) -> bool {
        let took = self.since.elapsed();
        let half = if self.spent > 0.0 {
            cost_now - self.cost >= self.spent / 2.0
        } else {
            took >= self.took / 2
        };
        took >= LEAST && half
    }
}

/// What to do about the app before the turn ends.
#[derive(Debug, PartialEq)]
enum Next {
    /// Show it to the model, with the request.
    Compare,
    /// Open it, to see whether the changes broke it.
    Open,
    /// Show the model what fails now.
    Again,
    /// Make this version current again.
    Back(u64),
    Nothing,
}

impl Looks {
    pub(super) fn has_app(&self) -> bool {
        self.app.is_some()
    }

    /// A call saved an app: `saved` is its result.
    pub(super) fn saved(&mut self, saved: &Value) {
        let app = saved["id"].as_str().map(str::to_string);
        if self.app != app {
            // Another app than the one before: nothing is known of it.
            *self = Self {
                app,
                rounds: self.rounds,
                check: self.check,
                told: self.told,
                readings: std::mem::take(&mut self.readings),
                ..Self::default()
            };
        }
        self.known.clear();
        self.version = saved["version"].as_u64().unwrap_or_default();
        self.made |= self.version == 1;
    }

    /// The model opened the app with `steps`, and `report` is what it reads of it. What goes wrong
    /// in the steps says nothing about how the app opens.
    pub(super) fn tried(&mut self, steps: &Value, report: &str) {
        self.readings.trial(report);
        let faults = canvas::trial::faults_in(report);
        if steps.as_array().is_some_and(Vec::is_empty) {
            self.opened_with(faults);
        } else {
            self.known = faults;
        }
    }

    fn opened_with(&mut self, faults: Vec<String>) {
        self.opened = self.version;
        let best = self.best.as_ref();
        if best.is_none_or(|(_, before)| faults.len() <= before.len()) {
            self.best = Some((self.version, faults.clone()));
        }
        self.faults = faults;
    }

    /// Whether the model had its last reply with tools for the app.
    fn over(&self) -> bool {
        let finishing = self.check.and_then(|check| check.finishing);
        finishing.is_some_and(|(told, left)| left == 0 || told.elapsed() >= MENDING)
    }

    /// What the model is told of a fault its last trial showed. It has the replies for a mend
    /// again, also where the check had its share.
    fn take_mend(&mut self) -> Option<String> {
        if self.known.is_empty() || std::mem::replace(&mut self.told, true) {
            return None;
        }
        if let Some(check) = &mut self.check {
            let again = (Instant::now(), TO_FINISH);
            check.finishing = check.finishing.map(|_| again);
        }
        let faults = format!("- {}", self.known.join("\n- "));
        Some(MEND.replace("{faults}", &faults))
    }

    /// Before the turn ends. `may`: the model can still be asked. A change to an app the person
    /// already had is small most times: it is opened, and not held against a whole request. One
    /// error can hide the next, so another error in place of the first is no reason to go back.
    fn next(&self, may: bool) -> Next {
        if self.app.is_none() {
            return Next::Nothing;
        }
        if self.rounds == 0 && self.made && may {
            return Next::Compare;
        }
        if self.opened != self.version {
            return Next::Open;
        }
        if !self.faults.is_empty() && may && self.rounds < ROUNDS {
            return Next::Again;
        }
        match &self.best {
            Some((good, before)) if before.len() < self.faults.len() => Next::Back(*good),
            _ => Next::Nothing,
        }
    }
}

impl TurnSteps<'_> {
    /// Before the turn ends: a call that shows the model the app this turn made, or one that now
    /// opens with an error. `may`: the turn can go on. When it cannot, or the model had its rounds,
    /// a version that opens worse than an earlier one goes back.
    pub(in crate::chat::turn::engine) async fn look_at_app(
        &mut self,
        may: bool,
    ) -> Option<ToolCall> {
        let looks = &self.pages.looks;
        let id = looks.app.clone()?;
        if self.request.unwatched.is_some()
            || !self.host.tries_apps()
            || self.halted()
            || self.closing()
        {
            return None;
        }
        let mut next = looks.next(may);
        if next == Next::Open {
            // It takes some seconds and the reply is already written: the chat says what it waits for.
            self.host.emit(ChatEvent::ToolPending {
                conversation_id: self.id.into(),
                name: "canvas_try".into(),
                lines: 0,
            });
            let mut cancel = self.cancel.clone();
            let look = tokio::select! {
                look = self.host.try_app((self.id, ""), &self.config_dir, &id, &[]) => look?,
                _ = cancel.wait_for(|stop| *stop) => return None,
            };
            self.pages.looks.opened_with(canvas::trial::faults(&look));
            next = self.pages.looks.next(may);
        }
        match next {
            Next::Compare => {
                let prompt = store::last_prompt(&self.conversation)
                    .and_then(|i| self.conversation.messages.get(i));
                let asked = prompt.map(context::message_text).unwrap_or_default();
                let asked = crate::support::text::clip(asked.trim(), ASKED);
                self.show_app(&id, &COMPARE.replace("{asked}", &asked))
            }
            Next::Again => self.show_app(&id, AGAIN),
            Next::Back(good) => {
                self.back_to(&id, good);
                None
            }
            Next::Open | Next::Nothing => None,
        }
    }

    /// The call that opens the app for the model, added to its reply, with what to do about it.
    fn show_app(&mut self, id: &str, what: &str) -> Option<ToolCall> {
        let call = canvas_call(serde_json::json!({ "id": id, "try": [] }))?;
        let Message::Assistant(reply) = self.conversation.messages.last_mut()? else {
            return None;
        };
        reply.content.push(AssistantContent::ToolCall(call.clone()));
        self.answers_again();
        self.pages.looks.rounds += 1;
        let cost = self.conversation.usage.charged();
        let (took, spent) = self.budget.so_far(cost);
        self.pages.looks.check.get_or_insert(Check {
            since: Instant::now(),
            cost,
            took,
            spent,
            finishing: None,
        });
        info!("chat turn: the app is opened before the turn ends");
        self.pages.task = Some(what.into());
        Some(call)
    }

    /// After a step: once the check had its share the model is told to finish, and then its
    /// replies are counted.
    pub(in crate::chat::turn::engine) fn end_check(&mut self) {
        let cost = self.conversation.usage.charged();
        let Some(check) = &mut self.pages.looks.check else {
            return;
        };
        if let Some((_, left)) = &mut check.finishing {
            *left = left.saturating_sub(1);
        } else if check.had_its_share(cost) {
            info!("chat turn: the check of the app had its share");
            check.finishing = Some((Instant::now(), TO_FINISH));
            self.pages.task = Some(FINISH.into());
        }
        if self.pages.looks.over() && !self.budget.spent(cost) {
            self.pages.task = self.pages.looks.take_mend().or(self.pages.task.take());
        }
    }

    /// Before the turn ends with an answer: has the model mend a fault its last trial showed.
    pub(super) fn mends_what_it_knows(&mut self) -> bool {
        let Some(task) = self.pages.looks.take_mend() else {
            return false;
        };
        info!("chat turn: the last trial of the app showed a fault");
        self.pages.task = Some(task);
        self.go_on = true;
        self.answers_again();
        true
    }

    /// What the next request tells the model besides the conversation, each at its place in it.
    pub(in crate::chat::turn::engine) fn notes_now(&mut self) -> Vec<context::PlacedNote> {
        if self.host.chat_state().has_steering(self.id) {
            self.new_guidance();
        }
        let place = self.conversation.messages.len();
        let told = |text: String| (place, cortex_kernel::finish::note(&text));
        let tasks = &mut self.pages.tasks;
        tasks.extend(self.pages.task.take().map(told));
        let mut notes = tasks.clone();
        notes.extend(self.note.take().map(told));
        notes
    }

    /// The person wrote meanwhile: what they ask for now is no part of the check, and has its time.
    fn new_guidance(&mut self) {
        if self.pages.looks.check.take().is_some() {
            self.drop_finish();
        }
    }

    /// Takes back that the check had its time: there is new work to do.
    fn drop_finish(&mut self) {
        let tasks = &mut self.pages.tasks;
        tasks.retain(|(_, told)| !told.contains(FINISH));
    }

    /// What the last request of the turn tells the model when it is the check that ends it.
    pub(in crate::chat::turn::engine) fn check_over(&self) -> Option<&'static str> {
        let over = self.pages.looks.over() && !self.host.chat_state().has_steering(self.id);
        let spent = self.budget.spent(self.conversation.usage.charged());
        (over && !spent).then_some(OVER)
    }

    /// Makes version `good` of the app current again, and says so in the chat. Not when somebody
    /// else saved it meanwhile.
    fn back_to(&mut self, id: &str, good: u64) {
        let dir = self.config_dir.as_path();
        let ours = canvas::load(dir, id)
            .is_ok_and(|app| app.versions.len() as u64 == self.pages.looks.version);
        if !ours {
            return;
        }
        match canvas::restore(dir, id, good as usize, "assistant") {
            Ok(_) => {
                info!("chat turn: the app's last version opened worse and went back");
                let ui_text = crate::chat::ui_language::shown_text(dir);
                let text = ui_text("The last change made the app fail as it opened, so the version from before it is back.");
                limits::note(self.host, self.id, &mut self.conversation, text);
            }
            Err(e) => warn!("the app's version from before could not be restored: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(version: u64) -> Value {
        serde_json::json!({ "id": "a", "kind": "app", "version": version })
    }

    fn faults(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| text.to_string()).collect()
    }

    /// An app this turn made, which the model saw once and then changed.
    fn compared(opened: &str) -> Looks {
        let mut looks = Looks::default();
        looks.saved(&app(1));
        assert_eq!(looks.next(true), Next::Compare);
        looks.rounds = 1;
        looks.tried(&serde_json::json!([]), opened);
        looks.saved(&app(2));
        assert_eq!(looks.next(true), Next::Open);
        looks
    }

    /// Five minutes and half of what the app cost, in money or, where the model is free, in time.
    #[tokio::test(start_paused = true)]
    async fn the_later_of_the_two_ends_the_check() {
        let minutes = |n: u64| Duration::from_secs(n * 60);
        let check = |took: u64, spent: f64| Check {
            since: Instant::now(),
            cost: 1.0,
            took: minutes(took),
            spent,
            finishing: None,
        };
        let (paid, quick, slow) = (check(10, 0.1), check(1, 0.0), check(30, 0.0));
        tokio::time::advance(minutes(4)).await;
        assert!(!paid.had_its_share(1.2), "too early");
        tokio::time::advance(minutes(2)).await;
        assert!(!paid.had_its_share(1.04) && paid.had_its_share(1.06));
        assert!(quick.had_its_share(1.0) && !slow.had_its_share(1.0));
        tokio::time::advance(minutes(10)).await;
        assert!(slow.had_its_share(1.0));
    }

    /// Told to finish, the model has some replies left, and no more than three minutes for them.
    #[tokio::test(start_paused = true)]
    async fn a_mend_that_was_begun_has_some_replies_or_three_minutes() {
        let looks = |left: usize| Looks {
            check: Some(Check {
                since: Instant::now(),
                cost: 0.0,
                took: Duration::ZERO,
                spent: 0.0,
                finishing: Some((Instant::now(), left)),
            }),
            ..Looks::default()
        };
        let (begun, done) = (looks(2), looks(0));
        assert!(!begun.over() && done.over());
        tokio::time::advance(MENDING - Duration::from_secs(1)).await;
        assert!(!begun.over());
        tokio::time::advance(Duration::from_secs(1)).await;
        assert!(begun.over());
    }

    #[test]
    fn changes_that_open_well_end_the_check() {
        let mut looks = compared("Error: a (line 3)");
        looks.opened_with(Vec::new());
        assert_eq!(looks.next(true), Next::Nothing);
    }

    #[test]
    fn only_an_error_earns_a_second_round_and_a_worse_version_goes_back() {
        let mut looks = compared("No errors.");
        looks.opened_with(faults(&["a"]));
        assert_eq!(looks.next(false), Next::Back(1), "nobody can be asked");
        assert_eq!(looks.next(true), Next::Again);
        looks.rounds = 2;
        assert_eq!(looks.next(true), Next::Back(1), "it changed nothing");
        looks.saved(&app(3));
        looks.opened_with(faults(&["b"]));
        assert_eq!(looks.next(true), Next::Back(1), "it still fails");
    }

    #[test]
    fn an_error_left_after_the_first_round_earns_the_second() {
        let mut looks = Looks::default();
        looks.saved(&app(1));
        looks.rounds = 1;
        looks.tried(&serde_json::json!([]), "Error: a (line 3)");
        assert_eq!(looks.next(true), Next::Again);
        looks.rounds = 2;
        assert_eq!(
            looks.next(true),
            Next::Nothing,
            "there is no better version"
        );
    }

    #[test]
    fn another_error_in_place_of_the_first_stays() {
        let mut looks = compared("Error: a (line 3)");
        looks.rounds = 2;
        looks.opened_with(faults(&["b"]));
        assert_eq!(looks.next(true), Next::Nothing);
        looks.saved(&app(3));
        looks.opened_with(faults(&["b", "c"]));
        assert_eq!(looks.next(true), Next::Back(2));
    }

    #[test]
    fn steps_of_the_model_say_nothing_about_how_the_app_opens() {
        let mut looks = compared("No errors.");
        looks.tried(&serde_json::json!([{ "click": "Go" }]), "Error: a");
        assert_eq!(looks.next(true), Next::Open);
    }
}
