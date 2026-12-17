## Context

`chat/automation/tasks/feeds.rs` holds the feed trigger of scheduled tasks (`Frequency::NewFeedItems`) and a hand-written string parser (`parse_feed`, `element`, `attribute`) that finds `<item>`/`<entry>` blocks by substring. It reads id, title and link only, mishandles nested elements (an Atom `<source><title>` inside an entry) and decodes only five entities. There is no tool to read a feed in a chat and no subscription list.

Untrusted content today: connector results from `email`, `browser` (the web fetch) and MCP servers go through `ToolRegistry::dispatch`, which removes smuggled hidden characters (`hidden_text::strip_smuggled`) and records the call's exposure (`exposure_of`: `browser` is web content). Exposure drives the untrusted-content gate: once a conversation has read untrusted content, a tool that can send data asks first, and an unattended run refuses it. Tools outside the registry (custom tools, script tools, computer use, OpenAPI) reach the same gate through `dispatch_external`, wired by `turn/tools.rs` `is_external`/`execute_external`.

## Goals / Non-Goals

**Goals:** subscriptions with OPML import and export; a `feeds_read` tool on the same untrusted-content path as the web fetch; network only to subscribed addresses and only on demand; a parser test.

**Non-Goals:** a reader page, background polling or an item cache, model-made subscriptions, changes to the feed trigger beyond the parser.

## Decisions

### D1. Parser on quick-xml, shared with the trigger

`quick-xml` 0.42 is already a direct dependency (Office import), so no new crate. `parse_feed` becomes a streaming reader over the events: it tracks whether it is inside `item`/`entry` and which child it is in, keeps the first `title`, `link` (text for RSS, `href` of `rel="alternate"` or no `rel` for Atom), `guid`/`id`, `pubDate`/`published`/`updated`/`dc:date`, and `description`/`summary`/`content`/`content:encoded`, by local name. Text, CDATA, the five predefined entities and character references are decoded as `office_import/xml.rs` does; other entities are dropped and a DOCTYPE is ignored (quick-xml never expands one), so a feed cannot point an entity at a file or blow up. Elements nested deeper inside an item (an Atom `source`) are skipped. The channel's own `title` is read for the subscription's name. Summaries are HTML in most feeds: they go through the web fetch's `html_to_text` and are clipped to 400 characters. The trigger keeps calling `parse_feed`; `FeedItem` gains `published` and `summary`. Alternatives: `feed-rs` (complete, but a new dependency tree with its own XML crate and a second XML parser in the app); keeping the string parser (the report's "reuse", but it cannot read summaries or nested Atom correctly).

### D2. Subscriptions in a sealed settings file

`SettingsFile::sealed("chat/feeds.json")` holds `{ feeds: [{ url, title, read: [ids] }], mark_on_read }`. `read` keeps at most 500 ids per feed (the oldest drop). Only `http`/`https` addresses are accepted. Adding fetches the address once (the person's action) and refuses a document with no RSS/Atom root. OPML import reads `outline` elements with `xmlUrl` at any depth with the same quick-xml reader, skips duplicates and fetches nothing; export writes OPML 2.0 with escaped attributes. Six commands in `tasks_commands.rs` (`chat_feeds`, `chat_add_feed`, `chat_remove_feed`, `chat_import_opml`, `chat_export_opml`, `chat_set_feed_options`), all `pub(crate)` (the chat's public-function budget is nearly spent); the tasks permission grows from 9 to 15 commands.

### D3. The tool is an external tool behind the registry's gate

`feeds_read` is a `ChatTool` with `connector_id: Some("feeds")`, `read_only: true`, offered from `tools_for_turn` when the subscription list is not empty (cached in `state_cache` on the feeds file, like custom tools). `turn/tools.rs` adds `"feeds"` to `is_external` and runs it in `execute_external`, so it goes through `dispatch_external`: the saved tool policy, the untrusted-content gate and `record_exposure`. In `cortex-tools`:

- `exposure_of("feeds", _)` is web content, not private (like `browser`).
- `sends_data("feeds", _)` is false: the tool sends nothing the model wrote; it requests only addresses the person subscribed to, with no parameters from the model.
- `dispatch_external` applies `hidden_text::strip_smuggled` to the result when the connector is one whose results are stripped in `dispatch` (`email`, `browser`, `mcp-*`, now `feeds`), through one shared predicate, so both paths strip the same connectors.

Marking items read changes only the tool's own bookkeeping in `chat/feeds.json`, so the tool stays read-only and never asks for approval; that also lets scheduled tasks (Unattended) use it. Layers: the tool lives in `chat/automation` (tasks); `turn/` calls down into it as it does for the other external tools; `html_to_text` comes from `tools/connectors/browser.rs`, a lower layer.

### D4. Network rules

`read` takes `feed` (a subscribed address or title; none means every subscription, at most 20) and matches it against the list before any request; an unknown feed is an error with no request. Requests use `support::http::client` (20 s timeout, the app's user agent), follow reqwest's default redirects, and stop reading a body past 2 MiB. Nothing fetches at startup; the scheduler's existing trigger is unchanged.

### D5. The one option (owner rule: a recommended default plus a setting for the alternative)

Whether reading an item marks it read is a real choice. Default: only `mark_read` marks (the person may ask for a summary without wanting items to disappear from "unread"). Alternative, as the advanced option "Mark items read once the assistant has read them" in the Feeds card, shown under "Mostrar opções avançadas". No other behaviour was in doubt.

### D6. Window

A "Feeds" card in Ligações → Web search (`pages/connections/feeds.ts`): the list with a remove button per feed, an address field with Add, "Import OPML" (a file input, read as text, sent to the command) and "Export OPML" (`core/files.ts` `saveFile`). The group's search words gain `rss`, `atom`, `feeds`, `opml`. The composer's Tools menu gets a "Feeds" row and the agent editor a "Feeds" choice; `tool-labels.ts` names the action. All three platforms: nothing here is platform-specific.

## Risks / Trade-offs

- [A feed host sees the person's IP and when the assistant reads] → only for addresses the person subscribed to, at the moment of a read they asked for or scheduled.
- [Prompt injection in item text] → web-content exposure gates every sending tool afterwards; smuggled characters are removed; summaries are clipped.
- [A huge or slow feed] → 2 MiB cap, 20 s timeout, 50 items per feed at most.
- [Feeds that are not well-formed XML] → the reader keeps the items read before the error.

## Migration Plan

None (no users yet). The feed trigger's stored `seen` ids keep working: ids are read the same way.
