## Why

Roadmap phase **R8 (Emagrecer, ligações de base)**, package R8.13, from report 07 §9: RSS and Atom are today only a task trigger (`tasks/feeds.rs`); the report asks for a `feeds_read` tool (list, read, mark as read) and OPML subscriptions, reusing the existing parser (priority 3, "RSS como ferramenta"). People follow projects, blogs and releases through feeds and want the assistant to read and summarise them, in a chat or in a scheduled task.

## What Changes

- **Subscriptions:** a list of feeds the person subscribes to, kept in `chat/feeds.json` (sealed by encryption at rest like the other settings files). Set up in Ligações → Web search, in a new "Feeds" card: add by address, remove, import and export OPML.
- **Tool `feeds_read`:** offered to the model only when there is at least one subscription. Actions: `list` (the subscriptions, no network), `read` (the newest items of one or every subscribed feed, with title, link, date, a plain-text summary and whether it was read), `mark_read` (item ids). It fetches only subscribed addresses, never an address the model gives.
- **Untrusted content:** the tool runs behind the tool registry's gate like the other tools outside it (`dispatch_external`), is classified as web content in `cortex-tools`'s exposure table (so after reading a feed, a tool that sends data asks first, and a scheduled run refuses it), and its result has smuggled hidden characters removed by the same function the web fetch uses (`hidden_text::strip_smuggled`).
- **Parser:** `parse_feed` is rewritten on `quick-xml` (already a dependency) and reads summaries and dates too; the feed trigger keeps using it.
- **Advanced option:** "Mark items read once the assistant has read them" (off by default; behind "Mostrar opções avançadas").
- Agents can be given the tool; the composer's Tools menu can turn it off.

## Capabilities

### New Capabilities

- `connections/feeds`: feed subscriptions, OPML import and export, and the `feeds_read` tool with its network and untrusted-content rules.

### Modified Capabilities

None.

## Impact

- Rust: `chat/automation/tasks/feeds.rs` (parser, subscriptions, OPML, tool), `chat/automation/tasks.rs`, `chat/commands/tasks_commands.rs` (six commands), `chat/turn/tools.rs` (external tool), `chat/turn/state_cache.rs`, `chat/turn/engine/turn_parts.rs`, `chat/commands.rs` (`TOOL_CHOICES`), `crates/cortex-tools/src/exposure.rs` and `registry/dispatch.rs`; generated `handlers.rs`, `permissions/commands.toml`, `core/generated/commands.ts`.
- Webview: new `pages/connections/feeds.ts`; `pages/connections.ts`, `core/connections.ts`, `chat/send.ts`, `chat/tool-labels.ts`, `pages/agents.ts`.
- `src-tauri/i18n/*.json` for the new strings.
- Network: a request goes only to a subscribed address, when the person adds it (to check it and read its title), when `feeds_read` reads it, or when a feed trigger runs. Nothing at startup.

## Out of scope

- A feed reader page in the app; the assistant reads the feeds.
- Fetching feeds in the background or caching their items; a read always fetches.
- Changing the feed trigger's behaviour (it only gains the new parser).
- Letting the model add subscriptions.
