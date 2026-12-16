# Tasks: chat-cards

## 1. Store: cards and share settings

- [x] 1.1 Add `ChatCard`, `CardItem`, `CardSource` and `ShareMode` to `cortex-store/src/store.rs`; `Conversation.card`, `Conversation.share_with_project` (default true), `ConversationSummary.share_with_project`; replace `Project.share_chats` with `share_mode` (default `cards`)
- [x] 1.2 In `index.rs`, keep the card in the index entry instead of the excerpt, bump `INDEX_VERSION`, replace `project_rows` with `project_cards` (other shared chats with a card); remove `project_digest`; adapt the index tests: `the_index_keeps_the_card`, `project_cards_read_no_conversation_file`, and a test that a chat with sharing off is left out
- [x] 1.3 Make `cortex_kernel::prompt::tokens` public for the budget

## 2. Card update and the prompt section

- [x] 2.1 Add `src/chat/grounding/chat_cards.rs`: the update prompt from the previous card and the new messages, the parser, the extract, `update(previous, conversation, ask)`, and `prompt_section(rows, budget)`; unit tests: only new messages reach a fake model, out-of-range citations are dropped, removed messages restart the card, the extract fallback (no model, unusable answer), the budget (stays within 1,200 tokens, most recent first, counts the rest)
- [x] 2.2 Add `profiles::runs_here(reference)` and `engine/cards.rs` (`card_model`, `refresh_card`), spawned after a turn ends; a test with a fake model on a `TestHost`: the card is saved, a second turn sends only the new messages, and nothing is written for a chat with sharing off
- [x] 2.3 Replace `project_digest` with `sibling_cards` in `engine/prompt.rs` and `system_prompt`; tests: a sibling card reaches the prompt with its chat's title, not for a chat in another project or none, not when the sibling's sharing is off or the project's share mode is off; adapt `the_digest_shows_another_chat_s_latest_answer` and the perf fixture to cards
- [x] 2.4 Add `share_with_project` to `UpdateConversation` and `chat_set_conversation`
- [x] 2.5 `search_chats` and `read_chat` leave out a project chat with sharing off (design D6, found in the app check); test `a_chat_kept_out_of_its_project_is_not_found_or_read`

## 3. Interface and strings

- [x] 3.1 Regenerate the TypeScript types; map the project settings switch to `shareMode`; new projects start with `shareMode: 'cards'`
- [x] 3.2 Add the "Share with the project" switch to the conversation menu for a chat in a project, with its toasts; `api.updateConversation` accepts `shareWithProject`
- [x] 3.3 Run `node scripts/ui-strings.mjs` and translate the new strings into pt (tu), es, fr, de and ar; verify `npm run check:i18n`
- [x] 3.4 Update `docs/performance.md` where it describes the digest

## 4. Checks

- [x] 4.1 In the running app (fresh profile, claude-haiku-5-5), the Alfama case: chat A decides "ficamos em Alfama"; new chat B answers and names A; with A's sharing off, B no longer knows; screenshots — A's card was written by Rápido (haiku) in about a second; B's prompt had "project's other chats" (141 tokens) and B answered "Alfama" naming A. A third chat then learned it from B's card (see design, Risks), so for the off case it was deleted and B's answer regenerated: with A off, B found nothing (its search_chats calls no longer list A)
- [x] 4.2 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate chat-cards --strict`; all pass — 1,138 Rust tests, interface tests, clippy, fmt, layers, statics, measure-plan, generate-commands, generate-types, openspec strict
