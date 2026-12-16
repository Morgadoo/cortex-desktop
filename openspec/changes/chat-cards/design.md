# Design: chat-cards

## Context

`master` at `28873b5e`:

- `Project { …, share_chats: bool }` (`crates/cortex-store/src/store.rs:341`). When on, `system_prompt` (`src/chat/turn/engine.rs:647`) calls `store::project_digest` (`store/rendering.rs:160`), which takes up to 8 rows from `index::project_rows` (title, date, the first 400 characters of the last answer, kept in the index entry since R1.2) and the prompt adds them as the OPTIONAL section "project's other chats" (`engine/prompt.rs:102`).
- R1.2 (`performance/turn`) requires that building this digest opens no sibling conversation file: the index entry is filled when the conversation is saved and read from the process-wide index cache.
- Background jobs after a turn already exist: `name_conversation` (titles, `engine/titles.rs`) and `learn_from_turn` (`engine/reflection.rs`). Both reload the conversation, call `ask_text`, then reload again and change only their own field before saving.
- R2.4 profiles: `profiles::resolve(dir, Profile::Fast)` returns a model of a provider the user set up, or a local model when Privado is on; it fails when there is none. Nothing else is contacted.
- The token measure of the context view is `cortex_kernel::prompt::tokens` (four bytes a token).

## Goals / Non-Goals

**Goals:** the Alfama case works; a card never rereads the whole chat; a chat can be kept out; no network call to anything the user did not set up; the sibling section has a measured budget; turn preparation still reads no sibling conversation file.

**Non-Goals:** showing or editing cards, the notebook, decisions, project search (R4.1, R4.3–R4.5).

## Decisions

### D1. The card lives in the conversation, and the index carries it

```rust
pub struct CardItem { pub text: String, pub messages: Vec<usize> }   // message indexes in `messages`
pub struct ChatCard {
    pub topic: String,
    pub found: Vec<CardItem>,          // what was decided or found
    pub open: Vec<CardItem>,           // open questions
    pub covers_upto: usize,            // messages[..covers_upto] are summarised
    pub by: CardSource,                // Model | Extract
    pub updated_at: DateTime<Utc>,
}
Conversation { …, card: Option<ChatCard>, share_with_project: bool /* default true */ }
ConversationSummary { …, share_with_project: bool }
```

The message indexes are the ones the transcript already uses for a turn (`TurnView.index`, bookmarks), so R4.5's citations can open the message. The index entry replaces its `excerpt` with `card: Option<ChatCard>`, filled when the entry is made from a saved conversation, as the excerpt was; `INDEX_VERSION` goes to 9 and the index rebuilds itself. `index::project_cards(dir, project, except)` returns `(summary, card)` for the project's other chats that share and have a card, in the sidebar's order, through `synced(.., Some(except), ..)`, so the R1.2 guarantee holds unchanged.

*Rejected:* one file per card under `chat/projects/<id>/cards/` (report 08 §4.2). The card would then need its own cache in the turn state and its own cleanup when a chat is deleted or moved; in the conversation it is deleted, trashed, restored, synced and encrypted with it, and the index already gives it to other chats without opening the file.

### D2. Incremental update after a turn

`engine/cards.rs::refresh_card(host, id)` is spawned after a turn ends without error or cancel (next to `learn_from_turn`). It loads the conversation and returns early when the chat is temporary, has no project, the project's `share_mode` is `off`, or the chat's `share_with_project` is off. Otherwise `grounding::chat_cards::update(previous, conversation, ask)`:

1. `start = previous.covers_upto` when it is ≤ `messages.len()`, else 0 and the previous card is dropped (messages were deleted or the answer was rewritten).
2. The new messages `messages[start..]` with text (tool calls and results left out) are numbered with their indexes, each clipped to 2,000 characters, the whole clipped to 12,000 from the end.
3. `ask(prompt)` gets the previous card as JSON plus the new messages and must answer JSON `{"topic", "found":[{"text","messages"}], "open":[…]}`. The answer is parsed (the first `{` to the last `}`), indexes outside `0..len` are dropped, items are capped (6 found, 4 open, 240 characters each; topic 160).
4. If `ask` returns nothing or the parse fails, `extract(previous, conversation, start)` updates the card instead: topic = the chat's title (or the previous topic); for each new exchange, one found item "the user's first line → the first sentence of the answer" citing both messages, keeping the last 6; open = sentences ending in "?" in the last answer, at most 2.

Then it reloads the conversation and sets only `card`, unless the stored card already covers more (a newer refresh won). A turn that started before the refresh saved keeps its own copy and may write the older card back when it saves; the next refresh then starts from the older `covers_upto` and covers those messages again. That costs one larger update, never a wrong card.

The model is asked through `Host::connect_model` + `call`, with a 60-second timeout; `ask` is a closure, so tests pass a fake model.

### D3. Which model writes the card

`card_model(dir, conversation)`:
- the chat's own model when it runs on this computer (`profiles::runs_here`: the built-in runtime or a local provider), so a chat kept local is not sent to a cloud summariser;
- otherwise `profiles::resolve(dir, Profile::Fast)` — Rápido, of the provider the user set up, or local when Privado is on;
- `None` when that fails: the extract is used and nothing is sent.

No other endpoint is involved, so the change adds no network call to anything the user did not set up. A card summarises text the user already sent to that provider in the chat (or to the user's own Rápido provider).

### D4. Sibling cards in the prompt, with a budget

`prompt::Context.project_digest` becomes `sibling_cards: Option<String>`, built in `system_prompt` when the chat is in a project whose `share_mode` is `cards`, by `chat_cards::prompt_section(rows, CARDS_BUDGET)` with `CARDS_BUDGET = 1_200` tokens measured by `cortex_kernel::prompt::tokens` (made public). Cards go most recent first; a card that would cross the budget is skipped and the rest still tried, and a last line says how many chats were left out. Each card is rendered as:

```
- Chat "Viagem" (2026-12-16):
  Topic: …
  Decided or found: … [messages 1, 2]
  Open: …
```

after a header that tells the model to build on them and to name the chat it used ("from the chat \"Viagem\""). The section stays OPTIONAL and keeps its name, so the context view and `fit` treat it as before. The chat's own `share_with_project` does not matter for what it receives: the switch says whether *others* see this chat.

### D5. Share settings

`ShareMode { Off, Cards }` (lowercase in JSON, default `Cards`, decision C2). `Project.share_chats` is removed; a stored `shareChats` is ignored. The project settings switch keeps its text and sets `shareMode` to `cards` or `off`. `UpdateConversation.share_with_project: Option<bool>` sets the chat's flag. In the ⋯ menu, the `move` entry also draws a `label.menu-item` with a switch "Share with the project" when the chat is in a project; changing it saves and refreshes the list, with a toast. Turning sharing off leaves the card in the conversation but no other chat receives it (the index filter), and no new card is written while it is off.

### D6. The chat tools respect the switch too

Found while trying the Alfama case in the app: chat B also called `search_chats`, which searches the whole history, so a chat kept out of sharing was still reachable through the tools. `search_chats` now drops hits for a project chat whose `share_with_project` is off (from the sidebar rows of the index, no file opened), and `read_chat` refuses such a chat. The sidebar's own search is unchanged: the user still finds their chat. Filtering `search_chats` by project is R4.5's.

## Layers

- `grounding/chat_cards.rs`: layer 1 (grounding). Uses `storage` (types) only; the model is behind a closure.
- `turn/engine/cards.rs`: layer 2 (turn). Uses grounding, models (profiles), storage.
- `models/profiles.rs` gains `runs_here`: layer 1.

## Approval and sandbox

The change runs no command and reads no file outside the app's data. A model is asked to summarise text the user already sent; it has no tools and its answer is parsed as data and stored, never executed. The card reaches other chats' prompts only inside the same project and only while both switches are on.

## Platforms

Linux, macOS and Windows alike: only app data and model calls; no platform code.

## Risks

- A wrong card misleads sibling chats. Mitigation: items cite messages, so R4.5 can show the source; the section is OPTIONAL and says these are summaries.
- What a sibling already learned stays in that sibling's own card: turning A's sharing off does not take back a fact chat B repeated before, since B's card now holds it too (seen in the app check). The switch stops A being used from then on; R4.4's decision log, with sources, is where a retracted fact gets its state.
- Cost: one Rápido call per finished turn in a shared project chat. Mitigation: only new messages are sent, clipped to 12,000 characters, and a failure costs nothing more (extract).
