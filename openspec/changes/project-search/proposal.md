# Proposal: project-search

## Why

Roadmap phase **R4 (Projetos)**, package R4.5. Sources: report 08 §7 phase 2 (`search_project`: cards + messages + notebook + library, BM25 + embeddings with RRF; clickable citations), phase 0 (`search_chats` filtered by project when the chat is in one) and §4.3 item 5 (retrieval on demand, only inside the project, answers citing the source chat with a link). R4's "Feito quando": "A pesquisa no projeto devolve resultados com citação clicável."

Since R4.2 (`chat-cards`) a project chat gets its siblings' cards in its prompt, within 1,200 tokens. What does not fit, and everything a card leaves out, can only be reached through `search_chats`, which searches the user's whole history (other projects included), knows nothing of cards or of the project's library, and answers with a chat id but no message. The answer cannot point the user at the message it drew on.

## What Changes

- **A built-in tool `search_project`**, offered only in a chat that belongs to a project. It searches, inside that project only:
  - the cards of the project's other chats (each decided/found and open item);
  - the messages of those chats;
  - the project's library (its files), through the existing library search;
  - and is built so the project notebook (R4.3) plugs in as one more source.
- **Ranking**: BM25 over cards and messages; when the user has an embedding model set up, semantic search too, merged by reciprocal rank fusion (the same fusion the libraries use). With no embedding model, BM25 alone. Message vectors are cached per project, so a message is embedded once.
- **Scope**: only the current project; only chats whose "Share with the project" switch is on; nothing from other chats when the project's sharing is off; never the asking chat itself, nor a temporary chat.
- **Citations**: each result carries a cite tag, `[chat:<first 8 characters of the chat id>#<message index>]` for a card item or message, `[document.ext]` for a library passage (as today). In the answer a chat tag renders as a pill with the chat's title; clicking it opens that chat and scrolls to the message, which flashes. Library tags keep their pills and numbered footnotes, which now also read `search_project`'s passages.
- **`search_chats` in a project chat** searches only that project's chats; a new `everywhere` argument searches all chats, for when the user asks about something outside the project. Outside a project nothing changes. Chats with sharing off stay excluded either way (R4.2).
- New interface strings in five languages.

## Capabilities

### New Capabilities

- `projects/project-search`: the `search_project` tool, its sources, ranking and scope, its citations and how they open, and the project scope of `search_chats`.

### Modified Capabilities

None: `search_chats` had no spec; its project scope is specified in the new capability.

## Impact

- `src-tauri/crates/cortex-store/src/index.rs`: the searchable text keeps one line per message so a hit knows its message index (index version bump, rebuilt by itself); `project_chats`, `chat_messages`; search with a filter.
- New `src-tauri/src/chat/grounding/project_search.rs` (layer 1): sources, ranking, the vector cache.
- `src-tauri/src/chat/base/tool_names.rs`, `turn/builtins.rs`, `builtins/recall.rs`, `builtins/schemas.rs`, `turn/engine/handlers.rs` (the chat's project and id passed to the tool), `engine/turn_parts.rs` (offered in project chats), `engine/prompt.rs` (how to cite), `cli/headless.rs`.
- `webview/pages/app/ui/markdown.ts`, new `webview/pages/app/chat/chat-citations.ts`, `chat/turn-actions.ts`, `chat/side-panels.ts`, `shell/search.ts`; strings in five languages.

## Out of scope

- The notebook and decision sources themselves (R4.3, R4.4): this change leaves the slot for them.
- A third share mode `full` (report 08 §4.2's `off | digest | full`): see design D5; the chat's own switch already decides what reaches other chats, and `read_chat` already returns a shared chat's messages.
- `read_chat` with a range of messages (report 08 §4.3 item 5).
- Searching from the project page (a search box in the interface); this change gives the assistant the tool.
- Reranking project results with the library reranker.
