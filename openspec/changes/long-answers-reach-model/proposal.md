## Why

Roadmap phase **R3**, package R3.25 `long-answers-reach-model`. On 19/12 the agent asked a question with `ask_user` and the person pasted an answer of about 9,000 characters. The model then said the answer reached it cut short and called `read_tool_output` for it, which failed: "There is no saved output with that call id in this conversation." A request treats the answer to `ask_user` like any tool result: once eight newer results follow it, it is cut to its first 600 characters, with a note to run the tool again, which for a question means asking the person again. Only results longer than 24,000 characters are saved for `read_tool_output`, so nothing could bring the rest back. A long result that could not be saved also went out with a note naming `read_tool_output`, which then found nothing. And the answer field was a one-line input, so a pasted answer lost its line breaks.

## What Changes

- **The person's answer is never cut.** An answer to `ask_user` is the person's own input, like a message they type: it is stored whole and every request carries it whole, however old or long. It no longer counts among the tool results a request sends in full.
- **A `read_tool_output` note always names a saved output.** Only a result whose whole was saved gets a note pointing at `read_tool_output`; a long result that could not be saved, or one still too long when a request is built, is cut with a note that says the rest was not kept.
- **The answer field keeps line breaks.** The free-text answer is a text area that grows with its text; Enter sends, Shift+Enter starts a new line, as in the composer.

## Capabilities

### New Capabilities

- `chat/long-tool-results`: what a request carries of long tool results and of the person's answers to `ask_user`, and the promise a truncation note makes.

## Impact

- Rust: `cortex-kernel` `context.rs` (`request_messages`, `head_and_tail_unsaved`), `chat/turn/engine/steps.rs` (`result_content`).
- Window: `webview/pages/app/chat/approvals.ts` and `composer.css` (the answer field).
- No new dependency, Tauri command or setting.
