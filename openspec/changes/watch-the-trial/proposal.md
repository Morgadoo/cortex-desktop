# Watch the assistant try the app

Roadmap phase R13, beside `one-prompt-loop`. Asked for by the owner on 2026-12-30.

## Why

After it makes an app, the assistant opens a copy out of sight and uses it: it clicks, holds keys and reads values. The chat only says "Trying the app", for up to a minute or more. The person cannot tell what is being done, whether it goes well, or whether the test does what a person would do. In one of our own runs the test placed the player on a button that nobody could press by walking onto it; somebody watching would have seen it.

## What changes

- The step "Trying the app" shows the copy that is being tried, live, while it runs.
- A drawn pointer goes to where a click or a press lands and marks it. Held keys are written on the picture.
- One line says which step it is and what it does, in plain words, and then how it went.
- Afterwards the step keeps the list of what was done and how each one went.

## Out of scope

- Real computer use: the steps are still sent to the page, and the person's pointer and keyboard are not touched.
- Taking over the copy, pausing it, or choosing steps by hand.
- Saving pictures of the steps with the chat. It is decided after the live view was used.
- Windows and macOS: an app cannot be tried there yet, so there is nothing to show.

## Impact

`canvas/trial.rs`, `trial/webkit.rs`, `trial/probe.js`, the turn's host, and the chat's step in `webview/pages/app/chat/`. No new dependency, network call or setting.
