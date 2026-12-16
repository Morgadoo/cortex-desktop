# Proposal: line-comments-review

## Why

Roadmap phase **R3 (Código)**, package R3.7. Source: report 08 §7, phase 5 ("Revisão, checkpoints, PR e merge": "comentários por linha enviados ao agente"), with §4 point 9 ("comentários por linha enviados em lote ao agente"), the review flow in §6 ("Enviar comentários ao agente" → a new turn with the comments, file:line) and case C4 ("Quero rever o ramo inteiro, comentar linhas e mandar o agente corrigir").

One of R3's "Feito quando" criteria is: *a comment on a line of the diff goes back to the agent and produces a change.* Today the Alterações panel (R3.1: "Por confirmar" and "Ramo" modes, Unified and Split views) only shows a diff. To ask for a fix the user must close the panel and describe the place in words ("in `app.py`, around the loop that…"), which is slow and imprecise. Every comparable tool (Codex, Kilo Code, Conductor; report 08 §3) lets the user comment on diff lines and send the batch to the agent.

## What Changes

- **Comment on a line or a range.** In the Alterações diff, in both modes and both views, the user picks a line (its line number, or the keyboard) or a range (Shift with the second line), writes a comment and adds it. The comment shows inline under the lines it is about.
- **Edit and remove before sending.** Each pending comment can be edited or removed in place.
- **Comments are kept per conversation until sent.** They survive closing and reopening the panel, switching modes and views, and a restart of the app; they are stored on this device with the page's other per-conversation conveniences (drafts, queue).
- **"Enviar comentários ao agente".** One button sends a single chat message that quotes each comment with its file, line or lines, and the commented code, in a compact form a model reads reliably; the comments are then cleared. While the agent is answering, the message is queued behind the running reply, as the composer's queue does.
- Keyboard use and labels as `ui/accessibility` requires; strings in five languages, counts through `plural()`.

## Capabilities

### New Capabilities

- `code/review-comments`: commenting on lines of the Alterações diff and sending the comments to the agent.

### Modified Capabilities

None. The `code/worktrees` requirements (modes, removal) are unchanged; this change adds to the panel they describe.

## Impact

- Webview only: new `chat/review-comments.ts` (the comment model, its storage and the message), new `chat/review-diff.ts` (the commentable diff), `chat/changes.ts` (uses them), new `styles/app/chat/review-comments.css` (in `order.txt`), strings in `src-tauri/i18n/*.json`.
- No backend change, no new command, no new permission. The message goes through the existing send path (`chat/send.ts → send`), so the agent's turn runs with the chat's existing folder scope and approval settings.
- Stored format: a new local-storage preference `cortex.reviewComments`; no migration (proposal rule: no users yet).
- No network call beyond the chat message the user sends. Linux, macOS and Windows alike: the feature is page code only.

## Out of scope

- Comments on untracked files (shown as "New file, n lines" without a diff) and on binary files.
- Sending comments to the pull request on the forge instead of to the agent, and threaded replies from the agent attached to each comment (report 08 mentions both for later; R3.8 covers the PR).
- Re-anchoring a comment when the diff moves under it: a comment whose line is no longer in the diff is still listed and still sent, with the code it was written about.
- Accept or reject per file or hunk, and checkpoints (R3.6).
- Moving the comments into the Tarefa entity (R3.2): they stay per conversation until that change needs them elsewhere.
