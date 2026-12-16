# Proposal: chat-cards

## Why

Roadmap phase **R4 (Projetos)**, package R4.2. Report 08 §4.2 (data model) and §7 phase 1, and §2.1's diagnosis: a project shares its chats today through `project_digest`, which gives a new chat the title and the first 400 characters of the *last answer* of up to eight sibling chats. That is an excerpt of how each chat ended, not what it decided: in the R4 acceptance case, chat A decides "ficamos em Alfama" and, two exchanges later, the excerpt of its last answer no longer says so, so a new chat B cannot answer "where are we staying?". There is also no way to keep one chat out of the project's shared context.

R4.3 (the project notebook), R4.4 (the decision log) and R4.5 (`search_project`) build on the card this change introduces, and on its message references.

## What Changes

- **A summary card per chat** (`ChatCard`), stored with the conversation: the topic, what was decided or found, and open questions, each item with the indexes of the messages it came from. It is updated after a turn ends, in the background, from the messages after the last one the card covers (`covers_upto`), together with the previous card; it never rereads the whole chat.
- The card is written by a model the user already set up: the **Rápido** profile (R2.4), or the chat's own model when that model runs on this computer, so a local chat stays local. With Privado on, Rápido is local. When no model resolves, or the model fails or answers something unusable, a **cheap extract** (no model) updates the card instead.
- **`Project.share_mode`** (`off` | `cards`, default `cards`, decision C2) replaces `Project.share_chats`; the project settings switch maps to it.
- **`share_with_project`** per chat (default on), with a switch "Share with the project" in the chat's ⋯ menu, shown only for a chat in a project. A chat with sharing off is never given to other chats (neither its card nor through `search_chats`/`read_chat`), and no card is written for it.
- **Sibling cards in the prompt**: a chat in a project that shares gets the cards of the project's other chats, most recent first, within a measured token budget (1,200 tokens, the same measure as the context view), each naming its source chat so the answer can cite it. This replaces `project_digest`. Chats outside the project never see them.
- No migration: old `share_chats` values and old chats without a card are ignored (rule "Sem migrações"); the conversation index rebuilds itself (version bump).

## Capabilities

### New Capabilities

- `projects/chat-cards`: the per-chat summary card, how it is updated, which model writes it, the share settings, and how sibling cards reach a chat's prompt.

### Modified Capabilities

- `performance/turn`: the digest requirement is replaced by the same guarantee for cards (no sibling conversation file is opened while a turn is prepared).
- `chat/simple-mode`: the conversation menu also shows "Share with the project" for a chat in a project.

## Impact

- `src-tauri/crates/cortex-store/src/store.rs` (`ChatCard`, `Conversation.card`, `share_with_project`, `ShareMode`), `index.rs` (cards in the index entry instead of the excerpt, `project_cards`), `store/rendering.rs` (`project_digest` removed).
- New `src-tauri/src/chat/grounding/chat_cards.rs` (layer 1): the update prompt and parser, the extract, the prompt section with its budget.
- `src-tauri/src/chat/turn/engine.rs`, `engine/prompt.rs`, new `engine/cards.rs` (refresh after a turn), `chat/commands.rs` + `conversations_commands.rs` (`shareWithProject`).
- `src-tauri/src/chat/models/profiles.rs` (whether a model runs on this computer).
- `webview/pages/app/chat/conversation-menu.ts`, `shell/projects.ts`, `pages/projects.ts`, `core/api.ts`; generated types; strings in five languages.

## Out of scope

- The project notebook, decisions and `search_project` (R4.3–R4.5), and the `full` share mode that R4.5 adds (search over sibling messages).
- Showing or editing cards in the interface (the project page, R4.1/R4.3).
- Updating a card on inactivity or on archive (report 08 §4.3 suggests it); this change updates after each turn.
- Moving a chat between projects keeps its card; nothing is recomputed.
