//! The app a turn made, opened out of sight before the turn ends.
//!
//! The person already has the app: its card is in the chat from the moment it was saved. What the
//! model reads then is what the app shows, with the request word for word, and it goes on once:
//! errors first, then what the person would miss most. After its changes the engine opens the app
//! again by itself, which costs no reply. Only an error earns another round, and a version that
//! opens worse than the one before it does not stay.

use super::*;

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
    /// Times the model was shown it.
    rounds: usize,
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
    /// A call saved an app: `saved` is its result.
    pub(super) fn saved(&mut self, saved: &Value) {
        let app = saved["id"].as_str().map(str::to_string);
        if self.app != app {
            // Another app than the one before: nothing is known of it.
            *self = Self {
                app,
                rounds: self.rounds,
                ..Self::default()
            };
        }
        self.version = saved["version"].as_u64().unwrap_or_default();
        self.made |= self.version == 1;
    }

    /// The model opened the app with `steps`, and `report` is what it reads of it. What goes wrong
    /// in the steps says nothing about how the app opens.
    pub(super) fn tried(&mut self, steps: &Value, report: &str) {
        if steps.as_array().is_some_and(Vec::is_empty) {
            self.opened_with(canvas::trial::faults_in(report));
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
                look = self.host.try_app(&self.config_dir, &id, &[]) => look?,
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
        self.pages.looks.rounds += 1;
        info!("chat turn: the app is opened before the turn ends");
        self.task = Some(what.into());
        Some(call)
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
