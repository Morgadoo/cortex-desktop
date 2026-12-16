# Design: project-search

## Context

`master` at `2823871f`:

- The conversation index (`crates/cortex-store/src/index.rs`) keeps each chat's sidebar row and, since R4.2, its card (`Entry.card`), plus a searchable text file per chat (`chat/index/text/<id>.txt`): the title, then what was said, one message after another with its own line breaks, so a match cannot be traced back to a message. `index::search` matches every word and orders title hits first, then the newest; `search_chats` relaxes to "most words" when nothing matches all.
- `search_chats` (`turn/builtins/recall.rs`) searches every chat, drops project chats with sharing off (R4.2 D6), and answers ids, titles, dates and a snippet.
- Library search (`grounding/embeddings.rs::search`) is hybrid: BM25 passages (`libraries::search`), plus semantic passages when `embeddings::ready`, fused by reciprocal rank; a reranker when one is set up. A project's files are the library `Project.library_id`.
- `cortex-retrieval` has the tokenizer, `Corpus` (BM25, optional prefix matching) and `fuse_ranks` (RRF over item indexes).
- A built-in learns the chat's project through hidden arguments the engine sets (`_project`, `_agent`, `handlers.rs`), never chosen by the model.
- In the window, an assistant turn is `.turn[data-index=i]` where `i` is the index of the *last* message folded into the turn (tool results and follow-up assistant messages fold in); a user turn's index is its own message. `scrollToTurn(i)` finds an exact `data-index`. The Ctrl+K search opens a chat at a message with a retry loop (`shell/search.ts::openAt`). `ui/markdown.ts` turns `[document.ext]` into library pills, and `side-panels.ts::numberLibraryCitations` numbers them with the passages from `search_library`.

## Goals / Non-Goals

**Goals:** the assistant finds what was said or decided anywhere in the project (cards, messages, files) and cites the message; a click on the citation opens it; nothing outside the project or from a chat that does not share is returned; BM25 works alone; the notebook can be added as a source without reshaping the tool.

**Non-Goals:** a search box on the project page; the notebook and decision sources; reranking; a `full` share mode.

## Decisions

### D1. The index keeps one line per message

`searchable(c)` writes the title line, then exactly one line per message in `c.messages`: the message's text with its line breaks turned into spaces, or an empty line when it has no text (a tool call). So line `k + 1` of the text file is message `k`. The sidebar search reads the same file and only splits words, so it is unaffected; `INDEX_VERSION` goes to 10 and the index rebuilds itself (no migration). Two readers are added:

- `index::project_chats(dir, project, except) -> Vec<(ConversationSummary, Option<ChatCard>)>`: the project's chats other than `except` that share, archived ones included, in the sidebar's order, through `synced(.., Some(except), ..)` like `project_cards`.
- `index::chat_messages(dir, id) -> Vec<(usize, String)>`: the non-empty message lines of a chat's text file with their indexes.

And `index::search_in(dir, query, limit, keep)` / `search_chats_in(dir, query, keep)` take a row filter, applied before the limit (filtering after it would let other projects' chats push the project's out of the top eight). `search` and `search_chats` stay as the unfiltered forms.

*Rejected:* a second per-message index file. The text file is already derived, cached and cleaned with the conversation; a marker line per message would leak into snippets.

### D2. One module ranks the project's sources

`grounding/project_search.rs` (layer 1):

```rust
pub enum Origin {
    Card { chat: String, title: String, message: Option<usize> },  // a card item, citing its first message
    Message { chat: String, title: String, message: usize },
    Library { library: String, document: String },
    // R4.3: Notebook { section: String }
}
pub struct Doc { pub origin: Origin, pub text: String, pub date: DateTime<Utc> }
pub struct Found { cite, kind, chat, title, message, date, library, document, text }
pub async fn search(dir, project: &Project, except: &str, query: &str) -> (Vec<Found>, Option<String>)
```

Sources are gathered per kind into ranked lists and fused, so a new source is one more list:

1. **Chats** (`chat_docs`), only when `project.share_mode` is `cards`: for each chat of `project_chats`, one doc per card item (topic + item text, citing the item's first message; an item citing none points at the chat) and one doc per message from `chat_messages` (clipped to 4,000 characters). Ranked by BM25 with prefixes (`Corpus::with_prefixes`); with embeddings, also by cosine similarity (top 20), and the two fused with `fuse_ranks`, meaning first (as the library does).
2. **Library**: `embeddings::search(dir, [project.library_id], query, 6)`, already hybrid; its note is passed on.
3. **Notebook** (R4.3): a third list.

The per-source rankings are fused once more with `fuse_ranks`, so each source gets the same weight whatever the number of its internal lists. The first 8 are returned. Equal documents (a card item and the message it cites) both stay: the card says what was decided, the message what was said.

### D3. Embeddings for messages: cached, bounded, and local chats stay local

With `embeddings::ready`, chat docs are embedded with the user's embedding model (`embeddings::embed`). Vectors are cached in `chat/index/project-vectors/<project id>.json` (sealed at rest like the rest of the index): the model and a map from a SHA-256 of the doc's text to its vector. Each search embeds only the docs it does not have, at most 256 per search (the rest are ranked by BM25 alone until a later search embeds them), and writes back only the vectors of current docs, so deleted messages leave the cache. When embedding fails, the search is BM25 only and the note says so, as `search_library` does.

A chat whose model runs on this computer (`profiles::runs_here`) is never sent to an embedding server that does not (anything other than the built-in model or a server on `localhost`/`127.0.0.1`/`::1`): its docs are ranked by BM25 only. This keeps R4.2's rule that a chat kept local is not summarised in the cloud. Other chats' text already went to their provider; it now also reaches the embedding endpoint the user set up for semantic search, the same endpoint their library documents go to. No other service is contacted.

### D4. The tool and its scope

`SEARCH_PROJECT = "search_project"` joins the built-ins (`Effect::Reads`). `tools_for_turn` offers it only when the conversation has a `project_id`; the engine injects `_project` (the chat's project) and `_conversation` (the chat's id), so the model cannot widen the scope. The tool answers an error outside a project. Output:

```json
{ "query": "…", "results": [
  { "cite": "[chat:1a2b3c4d#4]", "kind": "card|message", "chat": "<id>", "title": "Viagem", "message": 4, "date": "2026-12-16", "text": "…" },
  { "cite": "[contrato.pdf]", "kind": "library", "library": "…", "document": "contrato.pdf", "text": "…" } ],
  "note": "…" }
```

Texts are clipped to 400 characters around the first matching word. The system prompt's tool guidance gets one sentence when the tool is offered: search the project for anything decided or discussed in its other chats or files, and cite each result used with its `cite` tag right after the claim.

`search_chats` gets `_project` too and a boolean `everywhere`. In a project chat without `everywhere`, it searches only rows whose `project_id` is the chat's project; an empty result says to pass `everywhere` for the rest of the history. Chats with sharing off are excluded in both cases (R4.2). Outside a project, `everywhere` changes nothing.

### D5. No `full` share mode

Report 08 §4.2 proposed `share_mode = off | digest | full`, with `full` adding search over sibling messages, and R4.2's proposal deferred `full` to this package. It is not added: since R4.2 each chat's "Share with the project" switch already decides whether a chat reaches the others, and `read_chat`/`search_chats` already return a shared chat's messages, so a mode that withholds messages from `search_project` alone would protect nothing and add a setting (rule "simple by default"). `search_project` follows the existing settings: `cards` searches the sharing chats' cards and messages; `off` searches no other chat (the library and, later, the notebook only).

### D6. Clickable citations

- `ui/markdown.ts` turns `[chat:<8–36 hex or dash>#<n>]` into `span.cite.cite-chat` with `data-chat` and `data-message` (outside code and links), as it does for library tags. It stays the only place model text becomes markup.
- New `chat/chat-citations.ts` holds the logic, free of the DOM so it is tested in Node: the regex; `citedChats(parts)` reads the `search_project` results of a turn's tool calls (id, title, text); `resolve(prefix, known, rows)` finds the full chat id from those results, else from the sidebar rows; `turnFor(message, turnIndexes)` picks the turn that holds a message (the first turn whose index is ≥ the message, since a turn's index is its last message); `openCitation(target, deps)` navigates to the chat and scrolls when its turns are on screen, retrying as `openAt` does.
- `turn-actions.ts`, after rendering an assistant turn, replaces each `.cite-chat` with a button showing the chat's title and the snippet as its tooltip; a click calls `openCitation`. `scrollToMessage(i)` (exact turn, else the turn holding message `i`) is used by it and by Ctrl+K's `openAt`, which moves next to it. A tag whose chat cannot be resolved stays a plain pill and says so on click.
- `numberLibraryCitations` also reads `search_project`'s library results, so its library citations get numbered footnotes too.

## Layers

- `cortex-store/src/index.rs`: storage (layer 0).
- `grounding/project_search.rs`: layer 1. Uses storage, `grounding::embeddings`, `grounding::libraries`, `models::profiles::runs_here` (layer 1), `cortex_retrieval`.
- `turn/builtins/*`, `turn/engine/*`: layer 2.
- Interface: `ui/markdown.ts`, `chat/chat-citations.ts`, `chat/turn-actions.ts`.

## Approval and sandbox

The tool only reads the app's own data (the index, cards, the project's library) inside the chat's project; it runs no command, reads no user file outside the app's data and changes nothing, so it needs no approval (`Effect::Reads`). The model cannot choose the project: the engine sets it. The only network call is to the embedding endpoint the user configured, under D3's local rule.

## Platforms

Linux, macOS and Windows alike: app data, model calls and the webview; no platform code.

## Risks

- A cite tag the model invents (wrong index): the click opens the chat and scrolls to the nearest turn holding that index, or just opens the chat when the index is past its end.
- The first semantic search in a large project embeds up to 256 messages (seconds with a remote model). Mitigation: the cap, and the cache.
- Message text kept in the index is now one line per message; any reader of the text file that relied on the old layout would change. Only `index::search` reads it, and only splits words.
- Stale vector files of deleted projects remain under `chat/index/project-vectors/` until the index folder is removed; they hold vectors only, sealed at rest.
