## Why

R8.49 (continuous interface rounds, from the owner's request of 22 December recorded in `docs/visao-do-dono.md`). In the recorded Minecraft trial a person who asked for a game waited four minutes with no sign of progress while the model wrote the code. Then 528 lines of code opened by themselves in the middle of the chat. The plan stood twice on the screen and stayed on "Choose the technology" while the files were written, tested and changed. Looking up tools left a list of names such as `promote_tool` and `query_traces`. A command's result is raw JSON ("exit_code", "stdout_truncated"). When the reply ended, the chat stood on its last words and what it had made, the game itself, was out of sight above them. In a window of 1024 px, the app open beside the chat left the chat 350 px and was cut off itself. None of this helps a person who is not a programmer, and the wrong plan step misleads everyone.

## What Changes

- While the model writes code, a page or a file, the status line says so and counts the lines written so far.
- A code run is one line in the chat: what ran, how many lines, how it ended. It opens on a click. With advanced options on, the code is open while it runs, as today.
- The plan has one list in the chat, under the reply's latest plan, and one line above the chat that opens the same list. The current step is marked only while the model keeps its plan up to date.
- Looking up tools is one line, without the internal names.
- A command shows the command, what it printed and how it ended. The raw input and result stay behind advanced options.
- A run of activity with a single step has one title, not the same title twice.
- When a reply that made something ends, what it made is in view. The person's first move takes over, as before.
- In a narrow window the sidebar folds to its icons while something is open beside the chat, and unfolds when that closes.
- In Arabic, what a program prints keeps its own direction, and the steps have their icons and lines on the right.

## Out of scope

- The approval card, which changes after `folder-chat-isolation`.
- Making the model update its plan more often: that is the engine's work in `one-prompt-loop`.
- Showing the code itself while it is written.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `chat/simple-mode`: how code, plans, tool look-ups and commands read in a running and a finished reply, and what is in view when it ends.

## Impact

`src-tauri/src/chat/turn/engine/turn_parts.rs` and `base/events.rs` (the pending event carries a count), and the chat's step views in `webview/pages/app/chat/`, on Linux, macOS and Windows alike. New strings in five languages. No storage, permission or network change.
