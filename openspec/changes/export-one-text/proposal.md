## Why

A reply often sets a finished text apart (a letter, a regulation, a message). A person can copy it, or export the whole chat with every question in it, but cannot save that text alone as a file.

## What Changes

- The set-apart text gets an Export beside Copy: Word, PDF, Markdown and Print, the ones a document's card offers. Nothing is added to the app's library.
- A save dialog opens in the folder last saved to in this session, else in Documents, however the app was started.
- The tabs of a project page go to a second line instead of being cut at the window's edge.

## Impact

- `chat/toolkit/document_export.rs`, one new command, `support/dialogs.rs`, the writing block in `ui/markdown.ts`.
