## Why

R3 and R13.8a. Commands of a chat in a Code folder run in the same isolation as a code task, and every command follows one rule: Automatic works on its own where the work is isolated, and asks before a command runs on this computer.

## What Changes

- In a chat with a Code folder, `run`, `run_code` and background commands run isolated: the folder can change, Git can be read, and there is no home folder and no network.
- When a command needs more (a commit, a push, installing packages, a dev server for the browser), the assistant asks for it to run on this computer. The person sees a card that says so and may allow it for that chat.
- Where nothing isolates commands, Automatic asks the same way, in every chat.
- A command on this computer gets a clean list of variables: what programs need, and no key of the app's.
- "Always allow" covers what the card says and nothing else: isolated commands, or this chat's work in its folder on this computer. What leaves the folder asks each time, in every mode.
- A routine asks before a command on this computer, as it does for its other questions.
- The file tools read Git's own files but do not write them.
- The commands of a code task and the renderers see the same parts of `/etc` and `/opt` as other runs.

## Capabilities

### Modified Capabilities

- `code/task-shell`: the isolation also covers chats in a Code folder.
- `permissions/session-scope`: background commands of such chats, and the variables of commands on this computer.
- `permissions/code-auto`: what Automatic runs without a card.
- `connections/messenger-approvals`: a command on this computer is approved in the app.

## Impact

`tools/connectors/bash` (new `place.rs` and `host.rs`), `chat/turn/tools/task_commands.rs`, `chat/turn/engine/runner/background.rs`, `chat/toolkit/{terminal.rs,sandbox/mounts.rs}` and `cortex-machines::task_shell`. No new dependency or setting. Twelve texts of the interface change, in the five translations.

Out of scope: commands that a person types in the Terminal panel, which keep the person's own variables; running hooks isolated; the wording and layout of the cards, which `automatic-scope` rewrites; macOS and Windows, which have no such isolation and ask.
