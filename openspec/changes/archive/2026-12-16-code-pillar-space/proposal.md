# Proposal: code-pillar-space

## Why

Roadmap phase **R3 (Código)**, package R3.4. Sources: report 04 L4 ("Código como espaço próprio": repositories and tasks, the mode pill, files/terminal/changes, ACP, importing sessions), report 03 §5 n.º 13 (human labels for the modes in Código) and n.º 17 (the Code bar keeps "Alterações (n)" and "Terminal"; Files and Debug go to "⋯"), and the R3 "Feito quando" ("Precisa de ti").

After R3.2 and R3.3 the Código pillar has repositories, tasks and live statuses, but:

- **Its home is a chat home.** Choosing Code opens a greeting ("Ready for a session in …?") with a message box, and the repositories and tasks sit below it as an afterthought. There is no single place that says what Código holds and what can be done: add a repository, start a task, bring in sessions from other tools.
- **The modes speak jargon.** "Auto", "Accept edits", "Plan" and "Ask" say little about who decides what (report 03 n.º 13).
- **The Code chat header overflows.** Files, Terminal, Changes, Debug, the token meter, outline, bookmarks, outputs, pin and share leave no room: the folder breaks over two lines and the title is cut (report 03 §3.5, n.º 17). R3.5 adds Prepare/Run/Tests to the same bar on its branch, which makes it worse.
- **Code settings live in Settings → Developer.** External agents (ACP) and "Import coding sessions" are about Código, but sit among advanced settings where a programmer does not look for them.
- **An approval can be answered in the wrong chat (safety).** The backend's approval request names no conversation, and every chat view draws the first pending request. With two tasks running, task A's "Allow writing `src/main.rs`?" card appears inside task B's chat, and the user approves it believing it belongs to what they are reading.

## What Changes

- **The Código home**: a page of its own: the title "Code", a line on what it is for, and three actions: **Add a repository**, **New task** (asks for the repository when there are several) and **Import sessions**. Below, the repositories with their tasks and status badges (R3.2/R3.3's list), then a quick session in a folder (the former home's folder picker, worktree switch and message box), then **External agents (ACP)**.
- **Mode labels**: the four modes get human names and a one-line explanation each, everywhere the mode pill shows: *Does it all* (Auto), *Edits on its own* (Accept edits), *Only plans* (Plan), *Asks before editing* (Ask). The modes themselves do not change.
- **The Code chat header**: shows only the folder and the title (each one line, ellipsis when long, the full text in a tooltip), **Changes (n)** and **Terminal**, and a **⋯** menu with everything else: Files, a reserved group for a task's run commands (R3.5's Prepare/Run/Tests), and the chat's other header controls (Debug, usage, outline, bookmarks, outputs, pin, share). Chats without a folder keep today's header.
- **ACP and import move to Código**: the Code home draws the ACP agents card and the import action. Settings keeps both entries (search still finds them), each now a short card with a link that opens the Code home.
- **Approvals stay in their own conversation (safety fix)**:
  - The approval request carries the id of the conversation whose turn asked (`conversation_id`; none for calls outside a conversation).
  - A chat view draws only its own conversation's approval cards (and those that belong to no conversation). The compare view draws each column's in that column.
  - Other chats show a "Needs you" line naming the chat that waits, with **Open**; the sidebar marks that chat's row "Needs you".
  - The answer names the conversation of the view it was given in. The backend refuses an answer whose conversation does not match the pending request's, and the request keeps waiting.
- Strings in five languages (European Portuguese with "tu"); counts through `plural()`; CSS on the design tokens.

## Capabilities

### New Capabilities

- `code/pillar`: the Código home and its actions, the mode labels, the Code chat header, and where ACP and session import live.
- `code/approvals`: approval requests belong to a conversation; where cards render, the "Needs you" pointer, and the backend's check of the answer.

### Modified Capabilities

- `chat/simple-mode`: the header requirement names the Code session's controls as `code/pillar` defines them (Changes and Terminal in the bar, Files in ⋯) instead of "Files, Terminal and Changes".

## Impact

- Rust: `tools/approvals.rs` (`PendingApprovals` keeps each request's conversation; `respond` checks it), `tools/commands.rs` (`respond_tool_approval` takes `conversation_id`, errors on a mismatch), `chat/base/approval.rs` (`request_approval*` take the conversation and send it, and the audit entry records it), `chat/turn/host.rs`, `chat/models/acp.rs`; `cortex-tools` `ApprovalGate::request` takes the call's conversation, `registry/dispatch.rs` passes `CallContext.conversation`; `permissions/commands.toml` unchanged (same command).
- Webview: new `chat/code-home.ts` (the Código home), new `chat/code-header.ts` (pure: which controls the Code header shows, labels and tooltips; + test), new `chat/approval-scope.ts` (pure: which requests a view shows, which wait elsewhere; + test); `chat/home-view.ts`, `chat/chat-view.ts`, `chat/approvals.ts`, `chat/compare-view.ts`, `chat/composer/composer.ts` (mode labels; + test), `shell/nav.ts`, `settings/models.ts`, `settings/profile.ts`, `settings/providers.ts`, `core/api.ts`; `styles/app/chat/*.css`.
- No stored format changes. No network call; nothing leaves the computer. Linux, macOS and Windows alike (the folder name is split on both `/` and `\`).

## Out of scope

- Hiding the mode pill in Chat (report 03 n.º 13's first half): the mode still governs connector calls there; a later simple-mode change can decide it.
- The repository board (R3.9), PR states (R3.8), per-task external agents (R3.10).
- R3.5's Prepare/Run/Tests themselves: this change leaves them a group in the ⋯ menu; R3.5 fills it.
- Approval requests from calls outside any conversation (scheduled runs that ask): they still show in any chat view, as today.
- Moving Ctrl+K entries or the Settings schema: both Settings entries stay, as links.
