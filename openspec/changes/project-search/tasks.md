# Tasks: project-search

## 1. Index: messages with their indexes, project rows, filtered search

- [x] 1.1 In `index.rs`, write one line per message in the searchable text (empty for a message without text), bump `INDEX_VERSION` to 10; add `project_chats` and `chat_messages`; add `search_in`/`search_chats_in` with a row filter applied before the limit
- [x] 1.2 Tests: message lines keep their indexes; `project_chats` leaves out other projects, the asking chat and chats with sharing off; a filtered search is not crowded out by other chats

## 2. Ranking and the tool

- [x] 2.1 New `grounding/project_search.rs` (layer 1): `Origin`, `Doc`, `Found`, chat docs from cards and messages, BM25 with prefixes, the library list, fusion per source; the notebook slot
- [x] 2.2 Semantic ranking when an embedding model is set up: the per-project vector cache keyed by text hash, at most 256 new vectors a search, local chats only to a local embedding model; BM25 alone otherwise or on failure, with a note
- [x] 2.3 `SEARCH_PROJECT` built-in: name, schema, `run` arm, offered only in project chats (`tools_for_turn`), `_project` and `_conversation` injected by the engine, the prompt's citation sentence, headless read-only list
- [x] 2.4 `search_chats` in a project chat searches only the project's chats unless `everywhere` is true
- [x] 2.5 Tests: ranking (the message with the asked words first, the card item next, fused order stable); scope (other projects, sharing-off chats, the asking chat and a project with sharing off excluded); the BM25-only path with no embedding model; the cite tags and message indexes; `search_chats` scoped and `everywhere`; the tool is offered only in a project chat

## 3. Citations in the interface

- [x] 3.1 `ui/markdown.ts`: `[chat:<id>#<n>]` becomes a `.cite-chat` pill
- [x] 3.2 New `chat/chat-citations.ts` (regex, `citedChats`, `resolve`, `turnFor`, `openCitation`) with `chat-citations.test.ts`: the citation opens the right chat at the right message
- [x] 3.3 `turn-actions.ts`: chat pills become buttons with the chat's title that open the message; `scrollToMessage` used by them and by Ctrl+K; library footnotes read `search_project` passages
- [x] 3.4 Run `node scripts/ui-strings.mjs` and translate the new strings into pt (tu), es, fr, de and ar; `npm run check:i18n`

## 4. Checks

- [x] 4.1 In the running app (fresh profile, claude-haiku-5-5): a project with 2–3 chats, a question in a new chat that needs `search_project`, the answer's citation opens the cited message; screenshots — project "Lisboa" with chats A (two decisions), B (flight) and C; C asked where the first dinner is, haiku called `search_project` and cited `[chat:…#2]`, shown as a pill named after A; clicking it opened A with message 2 highlighted. Found and fixed during the check: the step label, its plural and icon (`tool-labels.ts`, `transcript.ts`), result rows showing the snippet and chat name instead of the title four times, excerpts starting mid-word, and raw cite tags in the sidebar preview (now stripped in `index.rs`). Light and dark themes checked
- [x] 4.2 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate project-search --strict`; all pass — 1,154 Rust tests, 288 interface tests, typecheck, lint, build, i18n, fmt, clippy, layers, statics, measure-plan (no MISS, after moving the hidden-argument code out of `on_builtin` and narrowing the module's visibility), generate-commands, generate-types, openspec strict
