# Proposal: page-read-provenance

## Why

Roadmap phase **R1 (Base)**, package R1.8. Report 10 §6.2, R1 row: "Guardar o endereço e a data de cada página lida num formato estável", so that the personal Hub (R9) can create a Source ("Fonte") for every page read and cite it with address, date and hash, including pages read before R9 exists. Today nothing remembers which pages were read: the activity log keeps a truncated copy of a tool call's arguments, the reader keeps nothing, and the preview cache keeps only link cards.

## What Changes

- A **page-read log**: one line per web page Cortex read, in JSON Lines, one file per month under `chat/page-reads/`, encrypted at rest when that is on. Each line records, in a versioned format with English keys: the address asked for, the final address after redirects, the HTTP status, the time, the page title and content type when known, the size, a SHA-256 of the text that was handed on, how it was read, and the chat, agent or scheduled run it was read for.
- Recorded for **every path that reads a page**: the side-panel reader (`grounding/reader.rs`), the model's `browser` fetch and navigate tools, the `browser_view` tool, and saving a page to a library.
- **Not recorded** in temporary chats. Credentials in an address (`user:password@`) are removed before writing.
- Kept for 12 months, like the activity log, and erased together with it from Settings → Profile; the confirmation text says so.

## Capabilities

### New Capabilities

- `grounding/page-provenance`: the record of which web pages Cortex read, when, from where, for which session, and in what stable format.

### Modified Capabilities

None.

## Impact

- New `src-tauri/src/chat/storage/page_reads.rs` (layer 0, beside `storage/audit.rs`).
- Callers: `chat/grounding/reader.rs` (`read` gains the config folder), `chat/commands/search_commands.rs` (`chat_read_article`), `chat/grounding/libraries.rs` (`add_web_page`), `chat/turn/tools.rs` (after a `browser` connector call), the `browser_view` handler.
- `chat/commands/settings_commands.rs` (`chat_clear_audit` also clears page reads); `webview/pages/app/settings/profile.ts` (one changed string, five languages).
- `docs/architecture.md` (new path in "Where data lives").
- Prepares R9 (`cortex-hub`, Sources); depends on nothing in R1.

## Out of scope

- Keeping the page's content or a copy by hash (R9 stores originals in the artifact store).
- Any interface that lists or searches the page reads; export (it can join the activity log's export later).
- Search result lists (`web_search` hits) that were not opened, link preview cards (`grounding/preview.rs`) and site icons: they are not pages read.
- Pages the user opens in the in-app browser by hand.
