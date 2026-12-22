//! A whole page written in the reply itself, kept as the app it is.
//!
//! A lean request only names the `canvas` tool, so a model often answers with the page in a code
//! block and asks the person to copy it to a file. The page is taken as the `canvas` call the
//! model could have made: it runs the usual way, the person gets an app to open, and the model
//! writes its answer after it.

use super::*;
use rig_core::completion::message::{AssistantContent, ToolFunction, ToolName};

/// A shorter page is an example, which stays in the message.
const SMALLEST_APP: usize = 3_000;

/// What the model is told with the call's result.
const KEPT: &str = "[Note from the app, not from the user] The page you wrote in your message is now \
    the app above, which the user opens here with one click: there is nothing to copy or save. Your \
    message is not the place for its code; change it with `canvas`, its `id` and `edits`. Reply now with \
    what the user needs to know about it.";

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
        let arguments = serde_json::json!({ "kind": "app", "content": page });
        let name = ToolName::new(builtins::CANVAS).ok()?;
        let left = [&text.text[..block.start], &text.text[block.end..]].concat();
        *part = AssistantContent::text(left.trim());
        // With no id from the provider, one is issued for the call.
        Some(ToolCall::from_wire("", ToolFunction::new(name, arguments)))
    })?;
    reply.content.push(AssistantContent::ToolCall(call.clone()));
    Some(call)
}

impl TurnSteps<'_> {
    /// The page in the last message as a call, in an ordinary chat that offers `canvas`: a coding
    /// session writes files, and a run nobody watches has its own way to hand over its work.
    pub(super) fn keep_page(&mut self) -> Option<ToolCall> {
        let chat = self.conversation.workdir.is_none() && self.request.unwatched.is_none();
        if !chat || !self.offered.iter().any(|t| t.name == builtins::CANVAS) {
            return None;
        }
        let call = page_as_call(self.conversation.messages.last_mut()?)?;
        info!("chat turn: a page written in the message is kept as an app");
        self.offer_canvas();
        self.note = Some(KEPT.into());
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
