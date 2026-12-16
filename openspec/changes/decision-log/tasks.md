# Tasks: decision-log

## 1. The log (grounding)

- [ ] 1.1 `grounding/decision_log.rs`: `Decision`, `Status`, `DecidedBy`, `Source`; `add`, `propose` (dedupe, declined never again, cap), `accept`, `decline`, `replace`, `withdraw` (D1, D2); `decisions_section` within 800 tokens, active only (D5). Tests: add, accept (edited), decline then propose again, replace links, withdraw, refused transitions, the section has only active decisions and keeps its budget
- [ ] 1.2 `grounding/decision_log/stored.rs`: find, load, save (by the person or Cortex), delete, as a `decision` artifact (D1). Tests: created with the project as origin; a version per change; sealed on disk; not in the gallery
- [ ] 1.3 `grounding/decision_log/retraction.rs`: source keys from cite tags, `Retracted` from the index and the log, filtering card rows (D4). Tests: a line citing a chat with sharing off is hidden; a line citing a withdrawn decision or its source message is hidden; other lines stay

## 2. Cards, notebook, search (grounding)

- [ ] 2.1 `CardItem.from`; `chat_cards` fills it from the cited messages' tags, renders lines with tags, and parses the update's `decisions` (D3, D4). Tests
- [ ] 2.2 `project_notebook`: `Written.sources`, the model's `chats` numbers, `retract`, withdrawn decisions in the prompt; `project_context` with decisions first in the budget and `ContextInUse.decisions` (D4, D5). Tests: retract drops a section built only from a retracted chat and keeps the person's and mixed ones; budget with decisions; in-use count
- [ ] 2.3 `project_search`: `Origin::Decision`, retraction filter (D4, D6). Tests: a decision is found and cited; a withdrawn one is not; a hidden card line and a withdrawn decision's source message are not returned

## 3. Turn

- [ ] 3.1 `propose_decision` built-in, hidden arguments, `Effect::Memory`, offered in project chats, `decisions` event; card refresh files proposals; `TurnState::project_decisions`; the section in `engine/prompt.rs`; `Mode::Retract` in `engine/notebook.rs` (D3–D5). Tests on a `TestHost`: a proposal from the tool waits; the prompt has only active decisions; the retraction run drops the section after sharing is turned off and after a withdrawal

## 4. Commands

- [ ] 4.1 `commands/decision_commands.rs` (D8); retraction from `chat_set_conversation`; delete with the project; regenerate handlers, permissions, capabilities, TypeScript commands and types

## 5. Interface

- [ ] 5.1 `core/decision-log.ts` with tests; `ui/review-box.ts`; `pages/project-decisions.ts` in `PANELS.decisions` with its count (D7)
- [ ] 5.2 `[decision: …]` citations in `ui/markdown.ts` and `turn-actions.ts`; "Mark as decision" (`simple-mode.ts` entry `decision`); "Using:" counts decisions (`context-in-use.ts`, `chat-view.ts`); tests updated
- [ ] 5.3 Styles on tokens; strings with `node scripts/ui-strings.mjs` and translations (pt with "tu", es, fr, de, ar); `npm run check:i18n`; extend `e2e/user-journeys/projects.py` if it fits

## 6. Checks

- [ ] 6.1 In the running app (fresh profile, Secret Service mock, claude-haiku-5-5): a decision made and accepted in one chat reaches a second chat's answer and the Decisions tab; withdrawn, it is gone; the tab row with a long notebook; screenshots
- [ ] 6.2 The checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate decision-log --strict`
