# Proposal: web-search-guide

## Why

Web search without a key often fails: Bing answers programs with unrelated pages and DuckDuckGo
asks for a robot check (`docs/pesquisa-na-web.md`). The failure is now visible, but a person who
has never used an API key does not know what would fix it. Roadmap phase R13 (reliability for
people who are not technical).

## What Changes

- Connections, Web search shows a short guide to a free Tavily key while the engine is the
  keyless default: what a key is, a button that opens the sign-up page, one field, and "Test and
  use", which keeps the key only after one search with it succeeds.
- The notice under a failed search offers to set up that key.
- The description of the keyless default says that it often fails.
- With Private on, neither the guide nor the offer is shown.

## Out of scope

Another keyless source (Wikipedia is waiting for the owner's decision) and guides for other
services.
