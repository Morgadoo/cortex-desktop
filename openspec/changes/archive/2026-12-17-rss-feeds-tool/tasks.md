## 1. Parser and subscriptions

- [x] 1.1 Rewrite `parse_feed` on quick-xml with summaries, dates and the channel title; keep the trigger on it; parser tests for RSS 2.0, RSS 1.0, Atom, CDATA, entities and nested Atom `source` (design D1)
- [x] 1.2 Subscriptions in `chat/feeds.json`, OPML import and export, with tests for the round trip, nesting and duplicates (design D2)
- [x] 1.3 Commands `chat_feeds`, `chat_add_feed`, `chat_remove_feed`, `chat_import_opml`, `chat_export_opml`, `chat_set_feed_options`; regenerate commands

## 2. Tool and untrusted content

- [x] 2.1 `feeds_read` (`list`, `read`, `mark_read`), offered only with subscriptions; fetches only subscribed addresses with a size cap (design D3, D4)
- [x] 2.2 External tool wiring in `turn/tools.rs`; `feeds` as web content that sends nothing in `exposure.rs`; one predicate for stripping smuggled characters in `dispatch` and `dispatch_external` (design D3)
- [x] 2.3 Tests: unknown feed refused without a request; hidden tag characters removed; exposure marks the chat; mark read and the option (design D5)
- [x] 2.4 `TOOL_CHOICES` in Rust and the window, Tools menu row, tool label

## 3. Window and strings

- [x] 3.1 The Feeds card in Ligações → Web search with add, remove, import, export and the advanced option; search words (design D6)
- [x] 3.2 `node scripts/ui-strings.mjs` and translations in pt, es, fr, de and ar (pt uses "tu")
- [x] 3.3 Plan row R8.13 and `track.md`

## 4. Checks

- [x] 4.1 Run the checks in CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate rss-feeds-tool --strict`; all pass
- [x] 4.2 In the app: subscribe to a public releases feed, ask the chat (claude-haiku-5-5) to summarise its latest items, take a screenshot; remove the subscription and the test chat
