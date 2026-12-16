# Design: code-pillar-space

## Context

On `master` at `f43d423a` (R3.1, R3.2, R3.3, R3.6, R3.7 merged):

- The Code home is `HomeView` with `code = true` (`chat/home-view.ts`): a greeting with the folder picker, the composer, the worktree switch, and R3.2's `codeTasks()` list (`chat/code-tasks.ts`) with R3.3's badges.
- The chat header (`chat/chat-view.ts → renderHeader`) draws crumbs (project, folder, title) and the ids of `simple-mode.ts → visible('header', advanced)`; for a Code session the `code` id draws Files, Terminal and Changes.
- The modes are `composer/composer.ts → MODES` (`Auto`, `Accept edits`, `Plan`, `Ask`), drawn in the pill and its menu.
- ACP agents are `settings/models.ts → acpCard` (setting `acp-agents`); session import is `settings/profile.ts → importCodingSessions` (setting `import-coding-sessions`), both in Settings → Developer, advanced.
- Approvals: two paths emit `tool:approval_request` with `{request_id, connector_id, tool_name, input, reason}` and wait on `PendingApprovals` (`tools/approvals.rs`): the registry's gate (`InteractiveApprovalGate`, for connector calls; `CallContext.conversation` is known in `dispatch.rs → admit` but not passed to the gate), and `chat/base/approval.rs → request_approval_because` (for the engine's own approvals via `TauriHost::approve`, which knows its turn's conversation, and for ACP agents in `models/acp.rs`). The page keeps one global `state.approvals` list; `chat/approvals.ts → renderApprovals()` draws `state.approvals[0]` in whatever chat is open; `respond_tool_approval(request_id, approved, always)` answers by request id only.

## Goals / Non-Goals

**Goals:** Código reads as its own space with its actions in view; modes in plain words; a Code header that never cuts the title or folder; ACP and import where programmers look; an approval answered only in its own conversation, checked by the backend.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. Approvals belong to a conversation (layer: `tools/` bottom, `chat/base/` bottom)

- `PendingApprovals` keeps, per request id, the waiter and the conversation it belongs to:
  ```rust
  struct Waiter { tx: oneshot::Sender<ApprovalDecision>, conversation: Option<String> }
  pub fn register(&self, conversation: Option<&str>) -> (String, Receiver<ApprovalDecision>);
  pub fn respond(&self, request_id: &str, conversation: Option<&str>, decision) -> Answer;
  pub enum Answer { Delivered, Unknown, WrongConversation }
  ```
  `respond` delivers only when the given conversation equals the request's (both `None` counts as equal). On `WrongConversation` the waiter stays registered: the request is still pending and can be answered from its own chat. `Unknown` (already answered, timed out) is ignored as today.
- `respond_tool_approval(request_id, conversation_id: Option<String>, approved, always)` returns `Result<(), String>`: an error on `WrongConversation` ("This approval belongs to another chat. Open that chat to answer it."), which the page shows. The argument is optional in the IPC only so a missing key reads as `None`, which can answer only a request with no conversation.
- Both emitters add `"conversation_id"` to the payload. `ApprovalGate::request` (crate `cortex-tools`) gains `conversation: Option<&str>`; `dispatch.rs → admit` passes `context.conversation`. `request_approval` / `request_approval_because` gain `conversation: Option<&str>`; `TauriHost::approve` passes `self.turn`, ACP passes the conversation it runs for. The audit entry's `conversation` (empty today) is filled.
- Why check in the backend and not only in the page: the page is the attack surface the fix is about (a card drawn in the wrong place); the backend check makes "answered from another conversation's view" impossible even if a future view draws a card it should not.

### D2. Where cards render, and the pointer (webview, `chat/approval-scope.ts`, pure)

```ts
export function approvalsFor(all: readonly ApprovalRequest[], conversationId: string | null): ApprovalRequest[];
export function waitingElsewhere(all: readonly ApprovalRequest[], conversationId: string | null): string[]; // other conversations' ids, in request order, once each
```

- `approvalsFor(all, id)`: requests whose `conversation_id === id`, plus those with `conversation_id === null` (calls outside any conversation, as today). `approvalsFor(all, null)` gives only the latter.
- `renderApprovals(conversationId)` draws the first of `approvalsFor`, and its buttons call `respondApproval(request_id, conversationId, …)`: the **view's** id, never the request's, so the backend check compares what the user was looking at.
- `ChatView.update` draws `renderApprovals(this.id)` and, when `waitingElsewhere` is not empty, `approvalPointer(ids)`: "*Title* needs you: it is waiting for your approval. [Open]" (or, for several, a `plural()` sentence naming the first and the count) — the link opens the first.
- The compare view draws `renderApprovals(column.id)` in each column and `renderApprovals(null)` at the top.
- The sidebar: `conversationLink` marks a row whose id has a pending approval with a "Needs you" badge (task rows already show it from R3.3's status).

### D3. The Code chat header (webview, `chat/code-header.ts`, pure)

```ts
export type CodeBarId = 'changes' | 'terminal' | 'more';
export type CodeMenuId = 'files' | 'run' | 'debug' | 'usage' | 'outline' | 'bookmarks' | 'outputs' | 'pin' | 'share';
export function codeHeader(advanced: boolean, hasGit: boolean): { bar: CodeBarId[]; menu: CodeMenuId[] };
export function crumbLabels(title: string, workdir: string): { folder: string; folderTip: string; title: string; titleTip: string };
```

- Bar: `changes` and `terminal` (only when the folder is a git repository, as today), then `more`. Menu: `files`, `run` (R3.5's group; empty today, drawn only when it has items), then the header ids `visible('header', advanced)` has after `code` (`debug`, `usage`, `outline`, `bookmarks`, `outputs`, `pin` in advanced; `share` in both). So simple mode's ⋯ holds Files and Share.
- `renderHeader` uses `codeHeader` when the chat has a working folder, and today's path otherwise. The ⋯ menu is a popover of `menu-item`s built from the same buttons' actions; the usage meter becomes a "Usage" item opening `showContext`.
- Truncation is CSS: the crumbs get `min-width: 0`, each crumb `white-space: nowrap; overflow: hidden; text-overflow: ellipsis`, the folder at most a third of the width; the title button's text is a span that shrinks. `title` attributes carry the full folder path and the full title (`crumbLabels`). The actions never shrink (`flex: none`).
- "Changes (n)": the label is a whole sentence through `plural()`-free text with a number slot (`Changes ({0})`), plain "Changes" while unknown.

### D4. Mode labels (webview, `composer/composer.ts`)

`MODES` keeps its keys and order; labels and one-line descriptions change:

| Mode | Label | Line |
|---|---|---|
| `auto` | Does it all | Works without asking; only steps that are hard to undo ask first |
| `accept_edits` | Edits on its own | Changes files without asking; asks before commands and other actions |
| `plan` | Only plans | Looks around and proposes a plan; changes nothing |
| `ask` | Asks before editing | Asks before every change or command |

The pill shows the label; the menu shows label and line. Portuguese uses report 03's words: *Faz tudo*, *Edita sozinho*, *Só planeia*, *Pergunta antes de editar*. A test pins the four labels and that each has a line.

### D5. The Código home (webview, new `chat/code-home.ts`, layer of `chat/`)

`HomeView` with `code` draws `codeHome()` in place of the greeting/suggestions block:

1. `h1` "Code" and a line: "Repositories, tasks that each work on a branch of their own, and the agents that help."
2. Actions: **Add a repository** (`pickRepository`, exported from `code-tasks.ts`), **New task** (one repository: asks the title; several: a menu of repositories first; none: disabled, tooltip "Add a repository first"), **Import sessions** (`importCodingSessions`).
3. `codeTasks()` (R3.2/R3.3's list, its own "Add a repository…" button stays).
4. "Quick session": the folder picker sentence, the composer and the worktree switch, as before.
5. `acpCard()` under "External agents (ACP)".

The page scrolls (`.home.code-home` is a column, top-aligned). The composer stays attached, so typing on the Code home still starts a session (navigation spec: "Code opens a new Code session").

### D6. Settings keeps a link

The `acp-agents` and `import-coding-sessions` cards become `codeLinkCard(title, text)`: a card with the title, one line ("This now lives in the Code space.") and a button **Open Code** that closes Settings and navigates to `{ kind: 'home', code: true }`. The schema entries stay (search, levels), so no schema change. `acpCard` and `importCodingSessions` keep living in `settings/` (their modules) and are imported by `code-home.ts`; `chat/` importing `settings/` is already done by `home-view.ts`.

### Layers

All webview modules are in `webview/pages/app/chat/` (feature layer) or `settings/`; the pure modules import no DOM. Rust changes stay in their layers (`tools/` and `chat/base/` bottom; `chat/turn/` and `chat/models/` above), checked by `scripts/check-layers.py`.

### Approval and sandboxing

This change runs no command and reads no file. It narrows who can answer an approval: the backend answers a pending request only from its own conversation's view. Approval modes, policies and the sandbox are unchanged; the mode labels describe the existing behaviour (`cortex-kernel/approval.rs → needs_approval`).

## Risks / Trade-offs

- **A request with no conversation still shows everywhere.** Calls outside any conversation (a scheduled run with an interactive gate) have no better place; they keep today's behaviour and the backend accepts their answer only with no conversation named, which no chat view sends for them except through `approvalsFor`'s `null` case. Accepted.
- **Hidden-window chats**: a chat open in its own window (`SOLO_CHAT`) gets the same events and filters by its own id, so its card shows there and the main window shows the pointer.
- **R3.5 merge**: its `taskItems` go into the `run` slot of the ⋯ menu; the merge needs a small edit in `renderHeader`, noted in the tasks.
