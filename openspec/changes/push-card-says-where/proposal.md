## Why

When the assistant runs a command with `git push`, the approval card shows the command and says that it publishes the work. It does not say where to: `git push origin main` reads the same when the settings of the repository send it to another server. The app's own pushes name their addresses since `git-shows-where-a-push-goes`, which left the assistant's commands out. Roadmap phase R13 (reliability), as `approvals-cover-what-runs`.

## What Changes

- The card of a command that pushes names every address that the push goes to, read from Git by the code that the app's own pushes use, without user names, passwords and tokens.
- Where Cortex cannot be certain, the card says so in plain words and names no address.
- The same is in the message on the phone, except for a confidential chat, and in the activity log.
- The yes is for the addresses of the card: when they are others by then, the command does not run.
- The tools that run a command ask the assistant to give `git push` a command of its own, so that the card can name the address more often.

## Capabilities

### New Capabilities

- `permissions/push-destination`: what an approval card says of where a push goes, and what its yes covers.

## Impact

`cortex-kernel` (`approval/code_auto`), `chat/turn/tools`, `chat/base` (the card, the phone, the log), `task_pr.rs`, the descriptions of the two tools that run a command, and the card in the page. Two new sentences on the card and one on the phone, in five translations. No new dependency, command or setting.

## Out of scope

- When a card comes. No command asks that did not ask before, and none stops asking.
- Commands that push without saying so, such as a script with another name: they ask as any command does, and the card says nothing of a push.
