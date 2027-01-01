## Why

A button on a message sent only the number of that message. The view can be older than the chat: a sync brought a chat in which a message was deleted on another device, or the same chat is open in two windows. The number is then another message, and Cortex deleted, edited or rated that one. Found in the second review of `other-programs-files-stay-readable` (2026-12-31). Roadmap phase: R8 (robustness), maintenance of V1.2.

## What Changes

- What acts on a message by its number also says when the message was sent, or its text when no time was saved: delete one or several, edit and answer again, rewrite, rate and its reason, bookmark, branch from here, and "Should have used" of Adaptive.
- If one message is not the same any more, nothing is done. Cortex says that the chat has changed and shows it again.
- What was typed in an editor that goes away is put in the message box.

## Capabilities

### New Capabilities
- `chat/message-actions`: which message an action is about.

## Impact

`cortex-store::store::editing`, the chat commands, `webview/pages/app/chat`, one text in five languages. No stored format changes and no new network call. The same on Linux, macOS and Windows.

## Out of scope

- Showing a chat again as soon as it changes elsewhere.
- What acts by number and needs more than this check; see the design.
