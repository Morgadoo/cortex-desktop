## Why

Roadmap phase **R6 (Agentes)**, package R6.18 `agent-needs-you-list` (plan row added on 2026-12-17 at the owner's request; inspired by the Projects / Personal / Recents / Done sidebar of Raycast Agents, analysed in the Raycast and Appwrite study of 17/12, section 3 "Na app pessoal, já"). The owner's focus is the personal app: a personal agent that helps manage day-to-day projects.

Today what waits for the person is scattered: an approval card shows only in its own chat (with a "Needs you" badge on the chat's sidebar row), a scheduled run paused for approval shows on the Scheduled page (R6.19), a code task that needs a decision or a review shows on the Code list and the repository board (R3.3, R3.9), and a finished agent run's report sits in the gallery (R6.8). Nothing answers, in one look, "what needs me, what is working, what is done".

## What Changes

- **One place: Activity.** A new entry "Activity" at the top of the Agents pillar's sidebar list opens a page with three calm groups:
  - **Needs you:** approvals waiting in any chat, agent run, scheduled run or code task; scheduled runs paused for approval; failed runs not yet looked at; code tasks waiting for a decision or a review.
  - **Working:** agent runs, scheduled runs and code tasks running now (or queued), with how long they have run.
  - **Done:** runs and tasks that finished in the last 7 days, with a link to the run's report (R6.8) or the pull request; "Show more" lists the older ones.
- **Each row** says what it is, which agent or task, where it runs (this computer, the agent's machine, or a code worktree), the model, and one action: Open, Approve or Review. Only simple approvals are approved from the row; one that is irreversible or always asks (the rule R6.21 already uses, which covers R6.4's machine actions), one after untrusted content, or one in a confidential chat opens its full card instead. A row never shows a call's arguments, and a confidential chat's row shows neither its title nor its tool (R5.10).
- **Badge.** The count of "Needs you" shows on the Activity entry and on the Agents pillar entry, so it is seen from any pillar. It follows the existing events (approval requests and resolutions, chat events, `chat://scheduled-runs`, `chat://code-task`); nothing polls.
- **Simple mode.** The entry and the page are visible without "Show advanced options". No ranking, no statistics, no counts per person.
- **A setting** (owner's rule: a default plus a setting): "Approve simple steps from the Activity list", on by default, under the advanced options of Settings → Agents. Off: every approval row opens its card.
- **Approval payload.** Both approval paths add `irreversible` to the `tool:approval_request` event, computed by `remote_approval::irreversible`, so the page and the messenger apply one rule.

## Out of scope

- Organisation features from Raycast (shared projects, avatars, weekly team summary, ranking): R10/R11, and the ranking is rejected outright.
- Restoring approval cards after the window reloads (a request lives only as its event; unchanged).
- Grouping by project, as Raycast's "Projects" section does: Projetos already lists its chats; the list stays flat and calm.
- Plain chats in Working and Done (only their waiting approvals are listed): the Chat pillar is their list.
- Notifications: R6.19 and R6.21 already notify.

## Capabilities

### New Capabilities

- `agents/needs-you-list`: the Activity list, its three groups, its rows and actions, its badge and its live updates.

### Modified Capabilities

None.

## Impact

- `webview/pages/app/pages/activity-model.ts` (new; grouping, no DOM) and its tests; `pages/activity.ts` (new; the page and the scheduled-task feed).
- `core/state.ts` (`activity` page, scheduled tasks in the state), `core/pillars.ts`, `shell/sidebar.ts`, `shell/main.ts`, `core/prefs.ts`, `settings/permissions.ts`.
- `src-tauri/src/chat/base/approval.rs`, `src-tauri/src/tools/approvals.rs` (`irreversible` in the event), `src-tauri/src/settings/schema.rs` (the setting).
- `webview/styles/app/pages/activity.css` (new, tokens only); strings in five languages.
- No data format changes, no migration.
