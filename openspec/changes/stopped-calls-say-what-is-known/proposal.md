## Why

R1.4 and R3. When a reply was stopped, every call of its last step was told to the model as "Cancelled by the user.", also one that had finished and one that had never started. The model then did finished work again, or took for undone what a command had already changed.

When Cortex closed between keeping a step's calls and keeping their results, the model was told "No result provided", and the chat showed each of those calls as done.

## What Changes

- A call that finished before Stop keeps its real result.
- One that had not started, or whose approval card was waiting, says that nothing was done.
- One that was running says that it may have done part or all of its work, and to check before doing it again. One that is known to only read says that nothing was changed.
- A call whose result was not kept because Cortex closed says so, to the model and in the chat, with the same difference for one that only reads. This holds for chats saved before, too.
- The chat shows each of these in plain words, and never as done or as failed.
- Nothing is run again by itself.

## Capabilities

### Modified Capabilities

- `chat/unfinished-replies`: what is said of a call without a result.

## Impact

`src-tauri/src/chat/turn/engine` (new `stopped.rs`), `cortex-tools` (new `progress.rs`), the command that opens a chat, and `webview/pages/app/chat`. The format of saved chats does not change, and a chat with the earlier sentence is shown as before. Five new strings in five languages. No new dependency, permission or network address. The same on Linux, macOS and Windows.

Out of scope: the work that a stopped sub-agent had done, which is still not kept; background commands, which have a state of their own; external agents, whose steps are kept as text.
