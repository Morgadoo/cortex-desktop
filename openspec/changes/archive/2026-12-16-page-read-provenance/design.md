# Design: page-read-provenance

## Context

See proposal.md for why. Current behaviour, `master` at `836e100`:

- `grounding/reader.rs` `read(url)` (lines 257-299) fetches a page with `support::http::browser_client`, follows redirects (keeps `response.url()` as the final address), limits the size to 5 MB, and extracts an `Article { url, title, site, byline, published, image, blocks, words }`. **Its only caller is the side-panel reader command** `chat_read_article` (`commands/search_commands.rs:86-89`). The plan lists `reader.rs` as the module to change, but the model does not read pages through it.
- The model reads pages through the **`browser` connector** (`src-tauri/src/tools/connectors/browser.rs`, tools `fetch` and `navigate`, lines 171-175; both return JSON with `url` and `status`, `navigate` also `title`), and through **`browser_view`** (`chat/toolkit/webpage.rs`, a headless Chromium returning the rendered text). The user saves pages to a library with `libraries::add_web_page` (`grounding/libraries.rs:331`).
- The connector is outside `chat/` and has no config folder or conversation (`Connector::invoke` takes only the tool name and input, `registry/connector.rs:148`). The chat engine calls it from `turn/tools.rs` (around line 278) with the conversation id.
- The activity log (`chat/storage/audit.rs`) already keeps one JSON Lines file per month in `chat/audit/`, read and rewritten through `at_rest` under `cortex_store::file_lock::hold`, capped per month and kept 12 months, cleared by `chat_clear_audit` (`commands/settings_commands.rs:352`). It records tool calls with arguments cut to 300 characters, so it holds a truncated URL and no final address, status or hash.

## Goals / Non-Goals

**Goals:**
- One record per page read, by any of the four paths, in a format R9 can read without guessing.
- Local, sealed like the rest of `chat/`, no new network call, nothing kept in temporary chats.

**Non-Goals:**
- Storing content; deduplicating repeated reads (R9 decides how reads become Sources).

## Decisions

### D1. Same storage pattern as the activity log, own folder

New module `src-tauri/src/chat/storage/page_reads.rs` (layer 0, `storage/`), modelled on `audit.rs`: `chat/page-reads/<YYYY-MM>.jsonl`, appended under `file_lock::hold`, written with `at_rest::write` (sealed when encryption at rest is on), at most 50,000 lines a month, 12 months kept. A failure to record is logged and never fails the read.

*Rejected:* adding fields to the activity log entries. The activity log is a record of tool calls and approvals with a user-facing export and its own truncation rules; page reads also come from the user (reader, library) with no tool call, and R9 wants a format that can evolve on its own version number.

*Rejected:* a SQLite table (as `cortex-traces` uses). `traces.db` is not encrypted at rest (report 09 §2.2), and an append-only monthly file is what the activity log already proves out.

### D2. The record, format version 1

```rust
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageRead {
    pub v: u32,                       // 1
    pub at: DateTime<Utc>,            // when the response arrived
    pub url: String,                  // as asked for, userinfo removed
    pub final_url: String,            // after redirects, userinfo removed
    pub status: Option<u16>,          // absent for browser_view, which sees no HTTP status
    #[serde(default)] pub title: String,
    #[serde(default)] pub content_type: String,
    #[serde(default)] pub bytes: Option<u64>,     // body size when known
    pub text_sha256: String,          // hex SHA-256 of the text handed on (to the model, the reader or the library)
    pub via: Via,                     // enum, serialized "reader" | "browser_fetch" | "browser_navigate" | "browser_view" | "library"
    #[serde(default)] pub conversation: Option<String>,
    #[serde(default)] pub agent: Option<String>,
    #[serde(default)] pub run: Option<String>,
}
pub fn record(config_dir: &Path, read: PageRead);
pub fn list(config_dir: &Path, since: Option<DateTime<Utc>>) -> Vec<PageRead>;
pub fn clear(config_dir: &Path) -> Result<(), StoreError>;
pub fn without_credentials(url: &str) -> String;
```

Readers of the file ignore unknown keys and skip lines whose `v` they do not know, so later versions can add fields. The format is documented in `docs/architecture.md` under "Where data lives". Hashing uses the `sha2` crate already in the workspace.

The hash is of the text handed on, not of the raw bytes: that is what a later citation must prove was read, and for `browser_view` (a rendered page) there are no single raw bytes. R9 keeps the original separately.

### D3. Where each path records

- **Reader:** `reader::read(config_dir, url)` records `via: "reader"` after a successful extraction (no conversation: the user opened it). `chat_read_article` passes the config folder.
- **Library:** `add_web_page` records `via: "library"` with the text it stores.
- **`browser` connector:** the connector stays unaware of chats. `turn/tools.rs`, after `dispatch_with_transport` returns for connector id `browser` and tool `fetch` or `navigate`, builds the record from the returned JSON (`url`, `status`, `title`, the body text) and the turn's conversation, agent and run. A call that failed before a response (DNS, timeout) records nothing.
- **`browser_view`:** its handler records `via: "browser_view"` with the rendered text.
- **Temporary chats** (`conversation.temporary`) skip recording in both turn paths; the turn already skips memory writes for them (`turn_parts.rs:395-410`).

### D4. Clearing

`chat_clear_audit` also calls `page_reads::clear`. The confirmation in `settings/profile.ts:147` changes from "Every recorded tool call and approval is removed from this computer." to "Every recorded tool call, approval and page read is removed from this computer." No new setting.

### Platforms

Pure Rust file I/O through the existing `at_rest` and `file_lock` helpers, the same on Linux, macOS and Windows.

### Safety

No command runs and no network request is added: records are written after reads that already happened. Data stays in the user's folder, sealed when encryption is on. Addresses lose embedded credentials; query strings are kept because they identify the page, and the file is as private as the chats that caused the reads. A page's text is not stored, only its hash, so a page that contained injected instructions leaves nothing executable behind.

### Implementation notes

- `status` is optional: `browser_view` renders a page in a headless browser and never sees the HTTP status, so writing a made-up one would be false provenance.
- `via` is an enum (`Via`), serialized in snake case: a closed set (CONTRIBUTING rule 5).
- The `browser` connector now also returns `final_url` and `bytes` in its `fetch` and `navigate` results, so the turn can record the address after redirects (the model sees them too).
- `agent` is the agent's id; `run` is the turn's trace id.
- `turn/tools.rs` has one helper, `page_read`, that turns a page-reading tool's JSON (`browser` fetch or navigate, or `browser_view`) into a record; the `browser_view` handler records from its own result with it. The runner carries the session (`None` for a temporary conversation), set where it is built from the conversation.
- Worker turns (sub-agents) run in temporary conversations, so their reads are not recorded; R9 may want them.
- `list` has no caller in the app yet (R9 will be the first); it is the format's reference reader and is used by the tests.

## How it is tested

Rust unit tests in `storage/page_reads.rs`: `a_read_is_appended_as_one_line`; `records_survive_a_round_trip_in_format_1`; `unknown_keys_and_versions_are_skipped`; `credentials_are_removed_from_addresses`; `files_older_than_twelve_months_are_removed`; `records_are_sealed_when_encryption_is_on` (using the existing `at_rest` test key setup); `clear_removes_every_month`.

Turn tests in `turn/engine/turn_tests.rs`: `a_browser_fetch_records_a_page_read` (a stub `browser` connector registered in `TestHost` returns a page; the record has the conversation, final address, status and the hash of the text the model got); `a_temporary_chat_records_no_page_read`; `a_failed_fetch_records_nothing`.

`grounding/reader.rs`: the network part is not unit-tested today (only `extract` is); add `the_reader_records_what_it_extracted` against a local `TcpListener` serving a page, as other tests in the crate do for HTTP if available, else via a small `record_article` helper tested directly.

In the running app: open a source in the reader panel, ask the model to read a page, save a page to a library; then check `chat/page-reads/<month>.jsonl` has three lines with the right `via` (with encryption off), and that "Clear" in Settings → Profile removes them.

## Risks / Trade-offs

- [The log grows with heavy browsing agents] → monthly cap and 12-month retention, as the activity log.
- [A signed URL with a token in its query string is kept] → the file is local and sealed like the chat that holds the same URL; removing query strings would break provenance.
- [Concurrent writers (two turns reading at once)] → `file_lock::hold` serialises appends, as for the activity log.
- [R9 wants different fields] → the `v` field and "skip unknown versions" rule let R9 add a version 2 without rewriting old files.

## Migration Plan

None: a new folder; nothing existing changes.
