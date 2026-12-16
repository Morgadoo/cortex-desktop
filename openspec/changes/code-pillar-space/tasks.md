# Tasks: code-pillar-space

## 1. Approvals belong to their conversation (backend)

- [x] 1.1 `tools/approvals.rs`: `PendingApprovals` keeps each request's conversation; `register(conversation)`, `respond(request_id, conversation, decision) -> Answer`; the gate sends `conversation_id` (design D1)
- [x] 1.2 `cortex-tools`: `ApprovalGate::request` takes the call's conversation; `dispatch.rs → admit` passes `context.conversation`; test gates updated
- [x] 1.3 `chat/base/approval.rs`: `request_approval*` take the conversation, send it and record it in the audit; `TauriHost::approve` and ACP pass theirs
- [x] 1.4 `respond_tool_approval` takes `conversation_id` and fails on a mismatch; run `python3 scripts/generate-commands.py`
- [x] 1.5 Tests: an answer naming another conversation is refused and the waiter still waits, then the right one is delivered; no conversation answers only a request with none

## 2. Approvals in the page

- [x] 2.1 New `chat/approval-scope.ts` (`approvalsFor`, `waitingElsewhere`) and its test: a card of task A is not drawn in task B's view; requests with no conversation show anywhere; the pointer lists other conversations once each (design D2)
- [x] 2.2 `chat/approvals.ts`: `renderApprovals(conversationId)` answers with the view's id; `approvalPointer`; `core/api.ts` (`conversation_id`, `respondApproval`)
- [x] 2.3 `chat/chat-view.ts` and `chat/compare-view.ts` draw only their own; `shell/nav.ts` marks a waiting chat "Needs you"

## 3. The Code header and mode labels

- [x] 3.1 New `chat/code-header.ts` (`codeHeader`, `crumbLabels`) and its test: only the allowed controls in the bar, the rest in ⋯ by mode, no git hides Changes and Terminal; long title and folder keep their full text in tooltips (design D3)
- [x] 3.2 `chat/chat-view.ts`: a Code chat's header from `codeHeader`, the ⋯ menu, "Changes (n)"; CSS truncation on tokens
- [x] 3.3 `composer/composer.ts`: the mode labels and lines (design D4), with a test of the four labels

## 4. The Código home and settings links

- [x] 4.1 New `chat/code-home.ts`: title, line, the three actions, the list, the quick session, External agents (design D5); `home-view.ts` uses it; CSS on tokens
- [x] 4.2 `settings/models.ts`, `settings/profile.ts`, `settings/providers.ts`: the two settings become link cards that open the Code home (design D6)

## 5. Strings

- [x] 5.1 Run `node scripts/ui-strings.mjs`; translate the new strings into pt (European, "tu"), es, fr, de, ar; counts through `plural()`; `npm run check:i18n` passes

## 6. Verification in the app

- [x] 6.1 On :99 with a fresh test HOME and a throwaway repository: screenshots of the Código home and of a task header with a long title; two tasks running at once with claude-haiku-5-5 in "Asks before editing": task A's approval is not drawn in task B, B shows the "Needs you" pointer, and the sidebar marks A (done on Linux in Portuguese: the Código home with one repository and two tasks; task A titled with 88 characters in a 57-character folder: both crumbs end in "…", the title's tooltip shows it whole, the bar holds Alterações, Terminal and ⋯; with both tasks waiting, B drew only its own README.md card plus "… precisa de ti" with Abrir, and Abrir showed A's NOTA.md card; Settings → "ACP" → Abrir Código opened the Code home at the external agents. Found and fixed on the way: the task list repeated "Add a repository…" under the home's own action)

## 7. Checks

- [x] 7.1 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate code-pillar-space --strict`; all pass
