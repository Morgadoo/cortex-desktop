//! A whole page the turn would leave where the person cannot open it, kept as the app it is.
//!
//! A model asked for an app often answers with the page in a code block to copy to a file, or
//! writes it with code it runs and names a file in the chat's work folder. Before such a turn
//! ends, the page is taken as the `canvas` call the model could have made: it runs the usual way,
//! the person gets an app to open, and the model writes its answer after it.

use super::*;
use rig_core::completion::message::{AssistantContent, ToolFunction, ToolName};

/// A shorter page is an example, which stays in the message.
const SMALLEST_APP: usize = 3_000;

/// What the model is told with the call's result: where the page was, and what follows.
const IN_MESSAGE: &str = "The page you wrote in your message";
const IN_FOLDER: &str = "The page you left in the work folder, which the user does not see,";
const KEPT: &str = "is now the app above, and the user opens it here with one click: there is nothing to \
    copy, save or look for. To change it, use `canvas` with its `id` and `edits`. If the result above says \
    that something does not work, change that first. Then reply with what the user needs to know about it.";

/// What follows the first look at an app the turn made. It names no kind of app: the request does.
const COMPARE: &str = "Before this reaches the user: above is how your app opens for them, and nothing in it was used yet. \
    1. Use it now with `canvas` `try`: steps that start it, use each of its main parts and, where it has one, bring \
    about its end. Change what fails. 2. Hold the app against the request. What would the person who asked miss \
    first? Think of what they expect of such a thing without having said it, not only of the words they wrote. Write \
    the three most important gaps, one short line each, and close them with `edits`. 3. Use `try` on what you \
    changed. Then give your final answer: what the app does and how to use it, with no word about this check.";
/// What follows the next ones, after the app changed.
const AGAIN: &str = "Above is how the app opens after your changes. If something broke, change it. Otherwise give your \
    final answer: what the app does and how to use it, with no word about this check.";
/// Looks the engine takes by itself in a turn: one to compare, and after the changes that follow
/// one to see that they broke nothing, and one more when that led to a change.
const LOOKS: usize = 3;

/// What a turn knows about the pages it made.
pub(in crate::chat::turn::engine) struct Pages {
    pub(super) began: std::time::SystemTime,
    /// The person has an app, or anything else in a canvas, from this turn.
    opened: bool,
    /// The app the turn made or changed last.
    app: Option<String>,
    /// The turn made it, and did not only change it.
    made: bool,
    /// It changed since it was last tried.
    untried: bool,
    /// Times the engine looked at it by itself.
    looks: usize,
}

impl Default for Pages {
    fn default() -> Self {
        Self {
            began: std::time::SystemTime::now(),
            opened: false,
            app: None,
            made: false,
            untried: false,
            looks: 0,
        }
    }
}

impl Pages {
    /// Sees a call that ran.
    pub(super) fn observe(&mut self, call: &ToolCall, outcome: &tools::Outcome) {
        let arguments = &call.function.arguments;
        if call.function.name.as_str() != builtins::CANVAS
            || outcome.is_error
            || canvas::reading::asked(arguments).is_some()
        {
            return;
        }
        if canvas::trial::asked(arguments).is_some() {
            self.untried = false;
            return;
        }
        self.opened = true;
        // A hook may add lines after the result.
        let first = outcome.text.lines().next().unwrap_or_default();
        let saved: Value = serde_json::from_str(first).unwrap_or_default();
        if saved["kind"] == "app" {
            let app = saved["id"].as_str().map(str::to_string);
            let same = self.app == app;
            self.made = saved["version"] == 1 || (same && self.made);
            self.app = app;
            self.untried = true;
        }
    }
}

/// Where the one whole page in a code block of `text` is: the block, fences included, and the
/// page in it. `None` when there is none, more than one, or it is too short to be an app.
fn page_in(text: &str) -> Option<(std::ops::Range<usize>, &str)> {
    let mut found = None;
    let (mut open, mut at) = (None, 0);
    for line in text.split_inclusive('\n') {
        let (start, end) = (at, at + line.len());
        at = end;
        let fence = line.trim_start().chars().take_while(|c| *c == '`').count();
        match open {
            None if fence >= 3 => open = Some((start, end, fence)),
            Some((block, body, ticks)) if fence >= ticks && line.trim().len() == fence => {
                open = None;
                let page = text[body..start].trim();
                if whole_page(page) && found.replace((block..end, page)).is_some() {
                    return None;
                }
            }
            _ => {}
        }
    }
    found
}

fn whole_page(code: &str) -> bool {
    let starts = |with: &str| {
        code.get(..with.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(with))
    };
    let ends = |with: &str| {
        code.len()
            .checked_sub(with.len())
            .and_then(|at| code.get(at..))
            .is_some_and(|end| end.eq_ignore_ascii_case(with))
    };
    code.len() >= SMALLEST_APP
        && (starts("<!doctype html") || starts("<html"))
        && ends("</html>")
        && code.contains("<script")
}

/// Turns the page written in `message` into a `canvas` call that keeps it as an app.
fn page_as_call(message: &mut Message) -> Option<ToolCall> {
    let Message::Assistant(reply) = message else {
        return None;
    };
    let call = reply.content.iter_mut().find_map(|part| {
        let AssistantContent::Text(text) = part else {
            return None;
        };
        let (block, page) = page_in(&text.text)?;
        let title = canvas::folder_page::title_of(page).unwrap_or_default();
        let arguments = serde_json::json!({ "kind": "app", "title": title, "content": page });
        let call = canvas_call(arguments)?;
        let left = [&text.text[..block.start], &text.text[block.end..]].concat();
        *part = AssistantContent::text(left.trim());
        Some(call)
    })?;
    reply.content.push(AssistantContent::ToolCall(call.clone()));
    Some(call)
}

/// A `canvas` call the model did not write; with no id from the provider, one is issued.
fn canvas_call(arguments: Value) -> Option<ToolCall> {
    let name = ToolName::new(builtins::CANVAS).ok()?;
    Some(ToolCall::from_wire("", ToolFunction::new(name, arguments)))
}

impl TurnSteps<'_> {
    /// The model's `calls`. Where it made none and the turn `may` go on, the call that keeps a page
    /// it would leave, or the one that shows it the app it made.
    /// A reply that was `cut` goes on first.
    pub(super) fn or_keep_page(
        &mut self,
        calls: Vec<ToolCall>,
        may: bool,
        cut: bool,
    ) -> Vec<ToolCall> {
        if !calls.is_empty() || !may {
            return calls;
        }
        let kept = self.keep_page();
        let call = kept.or_else(|| if cut { None } else { self.look_at_app() });
        call.into_iter().collect()
    }

    /// A call that opens the app this turn made, before the turn ends, with what to do about what
    /// it shows. Once for every app a turn makes, and again after the changes that follow.
    fn look_at_app(&mut self) -> Option<ToolCall> {
        let first = self.pages.looks == 0;
        if self.request.unwatched.is_some()
            || !(first || self.pages.untried)
            || self.pages.looks >= LOOKS
            || !self.host.tries_apps()
            || self.halted()
        {
            return None;
        }
        let id = self.pages.app.clone()?;
        let call = canvas_call(serde_json::json!({ "id": id, "try": [] }))?;
        let Message::Assistant(reply) = self.conversation.messages.last_mut()? else {
            return None;
        };
        reply.content.push(AssistantContent::ToolCall(call.clone()));
        self.pages.looks += 1;
        info!("chat turn: the app it made is opened before the turn ends");
        // A change to an app the person already had is small most times: it is looked at, and not
        // held against a whole request.
        let next = if first && self.pages.made {
            COMPARE
        } else {
            AGAIN
        };
        self.note = Some(format!("[Note from the app, not from the user] {next}"));
        Some(call)
    }

    /// The page this turn would leave in its message or in the work folder, as a call added to the
    /// last message. Once in a turn, when it has given the person nothing to open, and only in an
    /// ordinary chat that offers `canvas`: in a coding session the files are the result, and a run
    /// nobody watches has its own way to hand over its work.
    fn keep_page(&mut self) -> Option<ToolCall> {
        let chat = self.conversation.workdir.is_none() && self.request.unwatched.is_none();
        let offered = self.offered.iter().any(|t| t.name == builtins::CANVAS);
        if !chat || !offered || self.pages.opened {
            return None;
        }
        let last = self.conversation.messages.last_mut()?;
        let (call, place) = match page_as_call(last) {
            Some(call) => (call, IN_MESSAGE),
            None if self.used_tools => (self.page_in_folder()?, IN_FOLDER),
            None => return None,
        };
        info!("chat turn: a page left out of reach is kept as an app");
        // Also when the call fails: the turn does not try again and again.
        self.pages.opened = true;
        self.offer_canvas();
        self.note = Some(format!("{place} {KEPT}"));
        Some(call)
    }

    fn page_in_folder(&mut self) -> Option<ToolCall> {
        use canvas::folder_page::{app_of, left_behind, title_of};
        let (dir, id) = (self.config_dir.as_path(), self.id);
        let page = left_behind(dir, id, self.pages.began)?;
        let title = title_of(&app_of(dir, id, &page).ok()?).unwrap_or_default();
        let call = canvas_call(serde_json::json!({ "kind": "app", "title": title, "page": page }))?;
        let Message::Assistant(reply) = self.conversation.messages.last_mut()? else {
            return None;
        };
        reply.content.push(AssistantContent::ToolCall(call.clone()));
        Some(call)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(filler: usize) -> String {
        let filler = "x".repeat(filler);
        format!("<!DOCTYPE html>\n<html><script>/* {filler} */</script></html>")
    }

    #[test]
    fn only_one_whole_page_is_an_app() {
        let app = page(SMALLEST_APP);
        let text = format!("Here it is:\n```html\n{app}\n```\nEnjoy.");
        let (block, found) = page_in(&text).unwrap();
        assert_eq!(found, app);
        assert_eq!(
            [&text[..block.start], &text[block.end..]].concat(),
            "Here it is:\nEnjoy."
        );
        // An example, a page the reply left open, a part of a page, and two of them stay as text.
        for text in [
            format!("```html\n{}\n```", page(10)),
            format!("```html\n{app}"),
            format!("```html\n{}\n```", app.replace("</html>", "")),
            format!("```html\n{app}\n```\n```html\n{app}\n```"),
            app.clone(),
        ] {
            assert!(page_in(&text).is_none());
        }
    }

    #[test]
    fn a_page_with_a_code_block_inside_is_kept_whole() {
        let app = page(SMALLEST_APP).replace("/* x", "/*\n```js\nx");
        let text = format!("````html\n{app}\n````\n");
        assert_eq!(page_in(&text).unwrap().1, app);
    }
}
