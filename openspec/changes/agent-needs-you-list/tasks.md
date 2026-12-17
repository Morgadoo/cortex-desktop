# Tasks: agent-needs-you-list

## 1. Plan

- [x] 1.1 Proposal, design, spec and tasks; `openspec validate agent-needs-you-list --strict`

## 2. Backend: one irreversible rule for the page

- [ ] 2.1 `base/approval.rs` and `tools/approvals.rs` add `irreversible` to `tool:approval_request` (D6)
- [ ] 2.2 Setting `approve-from-activity` in `settings/schema.rs` (Agents, advanced, switch on) (D5)

## 3. The model

- [ ] 3.1 `pages/activity-model.ts`: rows, the three groups, the 7-day window, place, model, action, confidential rows (D2)
- [ ] 3.2 Tests: grouping; badge count; a pending approval lands in Needs you (simple → Approve, irreversible → Review, confidential → no title); a finished scheduled agent run lands in Done with its report action; a code task with a PR lands in Done with the PR; older than 7 days goes to "Show more"

## 4. The page and the entry

- [ ] 4.1 `state.scheduledTasks`, loaded at startup and on `chat://scheduled-runs` and scheduled chats' turn events (D3)
- [ ] 4.2 `pages/activity.ts`: the three groups, rows, actions (Approve, Review, Open, Report, PR), "Show more", elapsed tick (D3, D4)
- [ ] 4.3 `activity` page in `state.ts`, `pillars.ts`, `main.ts`, Ctrl+K; the "Activity" entry with its badge in the Agents sidebar, the badge on the Agents pillar entry (D1)
- [ ] 4.4 The setting's row in Settings → Agents; `core/prefs.ts` (D5)
- [ ] 4.5 `styles/app/pages/activity.css` on tokens only
- [ ] 4.6 Strings in pt (tu), es, fr, de, ar; `npm run check:i18n`

## 5. Verify

- [ ] 5.1 App check on its own Xvfb with a fresh HOME and the mock keyring, claude-haiku-5-5: create an agent, run it, trigger an approval pause, schedule a task; screenshots of the three groups; stop everything by pid
- [ ] 5.2 CONTRIBUTING "Before you push", `generate-types.sh --check` (LC_ALL=C), `openspec validate agent-needs-you-list --strict`
