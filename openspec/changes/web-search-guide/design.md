# Design: web-search-guide

- One command, `chat_try_search_key` (`chat/commands/search_commands.rs`), in the commands layer;
  the request is in `chat/grounding/search.rs`. It asks the egress gate first, sends one fixed
  query with nothing of the person's, and only on success stores the key with `chat::secrets`
  (as the existing save does) and chooses Tavily.
- The model cannot call it, and it runs nothing and reads no files.
- The guide is interface only (`pages/connections/search-key-guide.ts`). Pages outside the app
  open in the browser only when a button or link is pressed.
- Linux, macOS and Windows use the same code; only Linux is checked for now, by the owner's
  decision of 22/12.
