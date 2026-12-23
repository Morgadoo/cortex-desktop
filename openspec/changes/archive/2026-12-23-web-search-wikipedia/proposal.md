# Proposal: web-search-wikipedia

## Why

Without a search key, web search often gives nothing: Bing answers programs with unrelated pages
and DuckDuckGo asks for a robot check (`docs/pesquisa-na-web.md`, option 2). On 22/12/2026 the
owner decided that Wikipedia is asked when that happens. Roadmap phase R13 (reliability for
people who are not technical); report `docs/reports/DECISOES.md`, table of changes.

## What Changes

- With the keyless engine chosen, a question that neither Bing nor DuckDuckGo answered goes to
  Wikipedia's official API.
- Its results are marked, for the model (which also learns that the web search failed) and for
  the person (the step, the sources, one quiet line under the reply).
- Never with Private on, also when Private allows internet search; never for a search limited to
  other sites; never for someone who chose SearXNG, Brave or Tavily.
- The description of the keyless engine says that Wikipedia is asked.

## Out of scope

Other keyless sources, news or price sources, and reading whole articles (the assistant's page
reading already does that).
