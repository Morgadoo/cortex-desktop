# Design: web-search-wikipedia

The request is in `chat/grounding/search/wikipedia.rs`; `search.rs` calls it only when the chosen
engine is the keyless one and both pages failed. Linux, macOS and Windows use the same code; only
Linux is checked, by the owner's decision of 22/12.

## Endpoint

The Action API of each edition, `https://<lang>.wikipedia.org/w/api.php`, with
`action=query`, `generator=search`, `prop=extracts|info`, `exintro`, `explaintext`,
`exchars=600`, `inprop=url`. Checked on mediawiki.org on 22/12/2026:

- "Wikimedia APIs" lists the Action API and the MediaWiki REST API as active.
  `api.wikimedia.org` and `/api/rest_v1/` are not used.
- REST `GET /w/rest.php/v1/search/page` gives only a highlighted fragment and a one-line
  description, and the fragment may stop mid-sentence. The Action API gives the search and the
  start of each article in one request.
- Risk: the `TextExtracts` extension behind `extracts` is "not actively maintained" (not marked
  deprecated). If it goes, the REST search is the replacement.

## Language

The wiki searches its own words, so the query's language matters more than the interface's: the
Portuguese question "qual é a montanha mais alta da Europa" gave no page at all on
`en.wikipedia.org`, and on `pt.wikipedia.org` gave Monte Elbrus among the first five.

- First edition: the query's language when its script or common words tell it, else the
  interface's, else English.
- Second, only if the first had no page about the question: English, or the interface's when the
  first was English. At most two requests.
- A search limited to `de.wikipedia.org` asks that edition only.

## Politeness

- Wikimedia's User-Agent policy asks for a way to reach the project. The app sends only its name
  and version (`Cortex/<version>`, as to every service), so Wikimedia may limit it sooner (its
  rate limits of 2026 give unidentified clients far less than identified ones). An address would
  go with every search of every person; adding a contact is the owner's choice and is open.
- One request at a time (a lock on the wait's file), 8 s timeout, no redirects, no retry.
- On 429, 503 with `Retry-After`, or the API's `ratelimited`, `maxlag` or too-busy errors, the
  search gives up, and nothing is asked until the time given has passed (60 s when none is, at
  most an hour). That time is kept in `chat/wikipedia-wait.json`, so it holds after a restart.

## Which pages are kept

The rule for scraped pages wants two pages with two of the question's words, or none is used.
An encyclopedia's one right article must not be lost, and its titles are short. Each article is
judged alone: it is kept if it has two of the words (or the only one), or if its title has one.
Extracts are read as HTML and reduced to text.

## The mark

The tool result carries `"source": "wikipedia"` and a `note` for the model: why the web search
failed, say the answer comes from Wikipedia, present nothing as news, prices or today's events,
and say when the question asks for that. The window reads `source` for the step's line, the
sources button and the line under the reply. If Wikipedia also fails, the failure mark and the
red notice are as before.

## Private

Wikipedia is skipped whenever Private is on, read so that unreadable settings count as on. This
is stricter than the egress gate, which lets the chosen engine through with "In Private, allow
internet search"; the gate is still asked before each request. Confidential chats never reach it:
the tool runner refuses `web_search` there.
