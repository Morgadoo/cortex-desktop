## Context

What the list needs is already in the window, or one call away:

- **Approvals:** `state.approvals`, filled by `tool:approval_request` and emptied by `tool:approval_resolved` (`shell/main.ts`). Each names its conversation; `approval-scope.ts` already keeps mini apps' requests (`app:`) apart.
- **Running turns:** `state.live`, from `chat://event` (`started`, `done`, `error`, `question`), with `startedAt`.
- **Conversations:** `state.conversations` (`agentId`, `taskId`, `codeTaskId`, `model`, `unread`, `confidential`, `updatedAt`), refreshed when a turn ends.
- **Scheduled tasks:** `chat_list_tasks` (`Task`: `needsYou: PausedRun`, `lastStatus`, `lastConversation`, `lastRun`, `agentId`, `model`). Today only the Scheduled page loads them; it reloads on `chat://scheduled-runs`.
- **Code tasks:** `state.codeTasks` and `state.taskStatus`, kept by `chat://code-task` (`code-status.ts`): `queued`, `running`, `needsYou` (approval, question, failed), `toReview`, `prOpen` with its CI, `merged`, `orphan`, `idle`.
- **Run reports (R6.8):** artifacts whose `origin.agentRun` names the agent and the task; `chat_gallery` lists them with `agentRun`.
- **Irreversible:** `chat/base/remote_approval.rs::irreversible` (R6.21): the kernel's risky calls, "always asks" (the app's own data, sending, paying), sends or pays by name, a machine's outbound actions (R6.4), or the Decisor at hard-to-undo or worse.

## Goals / Non-Goals

**Goals:** one calm place that answers "what needs me, what is working, what is done" across agents, scheduled runs and code tasks; a badge seen from any pillar; approve simple steps from the row; live, with no polling.

**Non-Goals:** organisation views, project grouping, statistics, notifications, restoring cards after a reload.

## Decisions

### D1. Where: a sidebar entry "Activity" in the Agents pillar, with the count on the pillar too

Two places were possible: the top of the Agents page, or an entry in the sidebar. The sidebar entry wins:

- The Agents page is the place to **manage** agents (cards, New agent, templates); putting a live list on top of it mixes two jobs and pushes the cards down. "Uma ideia, um sítio": the list is its own place.
- The Agents pillar's sidebar already has one fixed entry, "Scheduled", above the agents and their runs. "Activity" sits above it, as Raycast puts its lists in the sidebar. It is the pillar where runs live, and the pillar every user sees (Code is hidden in simple mode).
- The list also covers code tasks and plain chats' approvals, so its count must be visible from any pillar: the Agents pillar entry carries the same badge (expanded and folded sidebar). The badge is a pointer; the list is the one place.

The page is `{ kind: 'page', page: 'activity' }`, which belongs to the Agents pillar (`core/pillars.ts`). Ctrl+K lists it next to Scheduled.

### D2. The model (`pages/activity-model.ts`, no DOM)

`activityList(input, now, window)` takes plain data (approvals, live turns, conversations, agents, scheduled tasks, code tasks and statuses) and returns `{ needsYou, working, done, older }`, each a list of `ActivityRow`:

| Field | Values |
|---|---|
| `kind` | `approval` · `paused` · `failed` · `question` · `review` · `running` · `queued` · `finished` (closed set) |
| `source` | `chat` · `agent` · `scheduled` · `code` (what it is) |
| `title` | the agent, task or code task's name; `null` for a confidential chat |
| `detail` | the approval's question (`approvalTitle`), or `null` |
| `place` | `computer` · `machine` · `worktree` |
| `model` | `vendor/model`, or `null` |
| `action` | `open` · `approve` · `review` · `report` · `pr` |
| `at` | when it started (Working), asked (Needs you) or ended (Done) |
| ids | `conversationId`, `requestId`, `taskId`, `codeTaskId`, `agentId`, `prUrl` |

Rules, in order, each item listed once (a set of conversation ids already listed):

1. **Needs you.**
   - Every approval not of a mini app (`app:`), newest last. Its source is the conversation's (code task, scheduled task, agent, else chat). A scheduled task's `needsYou` with the same request id is folded into it. A paused run with no request in the window (the window reloaded) is listed by itself as `paused`, action `review`.
   - A live turn waiting on a question (`question`), action `open`.
   - A code task whose status is `needsYou` (approval or question already listed through its chat; `failed` here), `toReview`, `orphan`, or `prOpen` with CI failing: action `review` for `toReview`, else `open`.
   - A scheduled task whose last run failed or timed out and whose last conversation is still unread (`failed`), action `open`. Opening the chat marks it read, and it moves to Done; no new "dismiss" state.
2. **Working.** Live turns without an error, of an agent, a scheduled task or a code task's chat (`running`, `at` = `startedAt`); code tasks `running` or `queued` with no live turn in this window; a scheduled task whose `lastStatus` is `running` with no live turn.
3. **Done.** Conversations of an agent or a scheduled task not listed above, not archived, by `updatedAt`; code tasks `merged`, `prOpen` (CI not failing), or `idle` with a last run, by the PR's check, merge or last run time. Rows newer than the window (7 days by default) are `done`, older are `older` ("Show more"). Action: `report` for a scheduled run of an agent (R6.8 writes reports only for those), `pr` for a code task with a PR, else `open`.

**Approve inline** (`action: approve`) only when all hold: the setting is on (D5), the request is not `irreversible`, has no `risky` or `decisor` reason, did not follow untrusted content (`untrusted` or an untrusted reason), and its chat is not confidential. Otherwise `review`, which opens the chat with the full card.

**Place:** a code task's chat → `worktree`; an agent with a machine → `machine`; else `computer`. **Model:** the conversation's, else the task's, else the agent's.

**Confidential (R5.10):** a confidential conversation's row has `title: null` and `detail: null`; the page shows "A confidential chat" and "Needs your approval". No row ever shows a call's arguments.

No sorting by importance and no counts beyond the badge ("calm": no ranking, no stats). Within a group: Needs you by when it asked, Working by when it started, Done newest first.

### D3. Live updates, no polling

- The page subscribes to the state (`changed()`), which every existing event already triggers: approvals, chat events, conversations, code-task statuses.
- Scheduled tasks are added to the state (`state.scheduledTasks`), loaded once at startup and reloaded on `chat://scheduled-runs` and when a turn of a scheduled task's chat starts or ends (`chat://event` `started`, `done`, `error` for a conversation with `taskId`). The Scheduled page keeps its own load.
- Elapsed times: a 30-second display tick, only while the page is shown and has a Working row, rewrites the elapsed labels; it reads no data. Disposed with the page.
- The badge count is `activityList(...).needsYou.length`, computed when the sidebar draws.

### D4. Actions

- **Approve** calls `respondApproval(requestId, <the request's own conversation>, true)`: the person pressed Approve on that very request, so naming its conversation keeps the backend's same-conversation rule meaningful (a card is never answered for another chat). The activity log records it as any card decision.
- **Review / Open** navigate to the chat (a code task's own chat; a paused run's chat), where the full card or the review is.
- **Report** loads `chat_gallery` on click and opens the newest document whose `agentRun` has the row's agent and task; none found, it opens Biblioteca → Artefactos filtered to that agent (as the agent page's "Results" does).
- **PR** opens the pull request's address.

### D5. The setting

`approve-from-activity` (Settings → Agents, advanced, switch, default on): "Approve simple steps from the Activity list". A window preference (`cortex.approveFromActivity` in `core/prefs.ts`), declared in `settings/schema.rs` like `agent-needs-local-model`. Off: every approval row's action is Review. The owner's rule: two valid behaviours, the recommended default and a setting.

### D6. `irreversible` in the approval event

`base/approval.rs::request_approval_why` and `tools/approvals.rs::InteractiveApprovalGate::request` add `"irreversible": remote_approval::irreversible(tool, input, why)` to the `tool:approval_request` payload; `ApprovalRequest` gains `irreversible?: boolean` (absent = treated as irreversible, the safe side). One rule for the messenger and the list.

### Layers

- `pages/activity-model.ts`, `pages/activity.ts`: interface, `pages/` (full pages). The model imports only `core/` types, `chat/approval-title.ts` and `chat/approval-scope.ts` (no DOM).
- `chat/base/approval.rs` (layer 0) and `tools/approvals.rs` call `chat/base/remote_approval.rs` (layer 0), which they already use. `scripts/check-layers.py` holds.

## Approval and sandboxing

Nothing new runs, reads files or lets a model act. The list answers existing approval requests through the existing `respond` path, which still checks the request's conversation and records the decision in the activity log. Inline approval is limited to calls that are neither irreversible nor always-asking, did not follow untrusted content, and are not in a confidential chat; all others open the full card, which shows the call. No network call: the gallery and tasks are local commands.

## Platforms

Linux, macOS and Windows alike: the page is plain interface code over existing commands and events.

## Risks / Trade-offs

- **A failed run leaves Needs you when its chat is opened**, using the existing unread mark instead of a new "dismissed" state. Marking a chat unread again brings it back; acceptable and simple.
- **Approvals after a window reload** are not restored (pre-existing); a paused scheduled run still shows, from its task.
- **Report lookup** costs one `chat_gallery` call per click, not per draw.
- **The Agents pillar badge** counts code tasks and plain chats too; that is intended (one count for "needs you") and the tooltip says so.
