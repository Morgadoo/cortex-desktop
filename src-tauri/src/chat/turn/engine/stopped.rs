//! What is known of a call that ended without its result: the reply was stopped, or Cortex closed
//! before the result was kept. The model is told in the app's words, and `run-report.ts` reads
//! the same sentences for the window.

use std::future::Future;
use std::sync::OnceLock;

use cortex_kernel::tool::safe_name;
use cortex_tools::progress::Progress;
use futures::future::{BoxFuture, FutureExt};
use rig_core::conversation::pairing::{close_pending_with, pending_calls};

use super::*;
use crate::tools::registry::{Connector, ToolRegistry};

const NOT_STARTED: &str =
    "Not started: the reply was stopped before this call ran. Nothing was done.";
pub(super) const NOT_ANSWERED: &str =
    "Not started: the reply was stopped before the user answered. Nothing was done.";
pub(super) const MAY_HAVE_ACTED: &str = "Stopped while it ran: it may have done part or all of its work. Check what was done before you do it again.";
const ONLY_READ: &str = "Stopped before it finished. It only reads, so nothing was changed.";
const CUT_OFF: &str = "No result: Cortex closed, or the reply broke off, before this call's was kept. It may have done nothing, part or all of its work. Check what was done before you do it again.";
const CUT_OFF_READ: &str = "No result: Cortex closed, or the reply broke off, before this call's was kept. It only reads, so nothing was changed.";

/// One call of a step while it runs. Its result stays here when Stop drops the others.
#[derive(Default)]
pub(super) struct Made {
    progress: Progress,
    outcome: OnceLock<tools::Outcome>,
}

impl Made {
    /// Boxed: a call's state is large, and a step keeps several of them.
    pub(super) fn by<'a>(
        &'a self,
        run: impl Future<Output = tools::Outcome> + Send + 'a,
    ) -> BoxFuture<'a, ()> {
        let run = self.progress.of(run.boxed());
        async { drop(self.outcome.set(run.await)) }.boxed()
    }

    /// The call's result, or what is known without one. `reads`: it only reads.
    pub(super) fn told(self, reads: impl FnOnce() -> bool) -> tools::Outcome {
        let begun = self.progress.begun();
        self.outcome.into_inner().unwrap_or_else(|| {
            tools::Outcome::err(match begun {
                false => NOT_STARTED,
                true if reads() => ONLY_READ,
                true => MAY_HAVE_ACTED,
            })
        })
    }
}

/// Whether the tool `name` is known to only read with `input`. What the `registry` does not list
/// counts as acting, and so does `delegate`, whose workers can act.
pub(super) fn reads(registry: &ToolRegistry, name: &str, input: &Value) -> bool {
    if tools::only_reads(name) {
        return name != builtins::DELEGATE;
    }
    registry.connectors().iter().any(|connector| {
        let id = connector.id();
        let mut listed = connector.tools().into_iter();
        let tool = listed.find(|t| safe_name(&format!("{id}__{}", t.name)) == name);
        tool.is_some_and(|tool| {
            let says_so = tool.read_only == Some(true) && connector.vetted();
            let tool = ChatTool {
                name: name.into(),
                description: String::new(),
                parameters: Value::Null,
                connector_id: Some(id.into()),
                tool_name: tool.name,
                read_only: says_so,
            };
            says_so || tools::reads_only(&tool, input)
        })
    })
}

fn cut_off(registry: &ToolRegistry, name: &str, input: &Value) -> String {
    match reads(registry, name, input) {
        true => CUT_OFF_READ.into(),
        false => CUT_OFF.into(),
    }
}

/// Gives each call in `messages` that has no result what is known of it, right after its step.
/// Only in what is sent: the saved messages keep their places, which the chat's marks count by.
pub(super) fn close(messages: &mut Vec<Message>, registry: &ToolRegistry) {
    let is_step = |m: &Message| matches!(m, Message::Assistant(_));
    let mut end = messages.len();
    while let Some(at) = messages[..end].iter().rposition(is_step) {
        // Only up to the next step: some servers number their calls from one again in every reply.
        let calls = pending_calls(&messages[..end]);
        let results = calls.iter().map(|call| {
            let input = Value::Object(call.function.arguments.clone());
            let told = cut_off(registry, call.function.name.as_str(), &input);
            close_pending_with([call], &told)
        });
        let results: Vec<_> = results.collect();
        messages.splice(at + 1..at + 1, results);
        end = at;
    }
}

/// The same for the window, in the `turns` of `chat`. The calls of its last message have no result
/// yet while a reply is being `written`.
pub(in crate::chat) fn close_shown(
    turns: &mut [store::Turn],
    chat: &Conversation,
    written: impl Fn() -> bool,
    registry: &ToolRegistry,
) {
    for turn in turns {
        for (part, at) in turn.parts.iter_mut().zip(&turn.at) {
            let last = at + 1 == chat.messages.len();
            if let store::Part::Tool {
                name,
                arguments,
                output: output @ None,
                is_error,
                ..
            } = part
            {
                if !(last && written()) {
                    *output = Some(cut_off(registry, name, arguments));
                    *is_error = true;
                }
            }
        }
    }
}
