## Context

The coordinator accepted a list of ten points about Settings and Connections, ordered by what a person gains. This change is the first four built: local models, voice, chat and Connections. The rule for all of it: nothing is removed. A setting may be moved, joined or renamed, and stays reachable by its old words.

## Decisions

### D1. Voice has its own section, which replaces decision B8

B8 (`docs/reports/DECISOES.md`) said voice lives inside "Modelo". It answered a different question: how to keep the simple list short when it had four sections. Since then Model gained providers with groups, "This computer can run", the catalogue and the summary of who receives what, and voice ended up four screens down, under a heading nobody links with it. Six short sections are easier to read than five with one very long. R7.9 (voice presets) goes in this section.

"Images and voice" is split. Images stay in Model; the two voice fields become "Voice models". The old command wrote all of them at once with the value in use, so saving an image model also fixed the voice default of that day as if it had been chosen. Each half now writes only its own, and the field shows only what the person chose.

### D2. One judge for a local model

`fit::judge` answers for the profiles and for the catalogue:

- **Memory:** the file, with the projector when it comes along, plus half a gigabyte, in at most 70 % of the free memory. The catalogue used 98 %, so it offered models that the profile then refused.
- **Speed:** from the short test when there is one; else the catalogue's estimate by card and size.
- **Too slow** comes only from a measurement. An estimate can be wrong by a factor of two, and "not available" sends a profile to the cloud when Private is off. An estimate below 15 tokens a second says "slow", never "not available".

The words are "Answers fast", "Slow on this computer" and "Does not fit on this computer". A plain "Fast" beside the profile called Fast would read as "Fast: fast", or worse, "Fast: slow". Whether it was measured is said once under the list, not in each row, with the button that measures.

Rejected: keeping both lists and making them agree. The person would still have to choose between two Download buttons for the same file.

### D3. What is basic

The number of basic settings grows from 18 to 23. The count was a stand-in for "few things per screen". The five that move to Chat are one switch and one sentence each, on a page that had a single switch, and nobody would look for them under Profile's advanced options. Autocomplete is among them although it is off and sends drafts to the model, because its sentence says so, and hiding a privacy choice is worse than showing it.

### D4. Links follow the setting

Notices, the welcome, the message box and Ctrl+K link to a setting by its id. The section in the link was a second copy of what the schema knows, and it went stale once ("Recently deleted" opened Storage and backups). The dialog now takes the section from the schema. A test also checks that the section written in each link is the right one.

### D5. Connections: a row until it is set up

Telegram, Slack, Discord, and calendars and contacts use the same row as the apps above them. A click opens the form that exists today. A connection already set up keeps its place and shows its state ("Connected as …") in the row. The order never depends on the state, so nothing moves when it changes.

Podman and Docker show when advanced options are on, when an agent has a machine of its own, or when the person comes from something that asks for an engine: "Connect Podman" in the agent wizard and on an agent's page, or a search for it in Settings. Code tasks do not count: their commands run in the basic sandbox without one.

## Risks

- Someone used to the old place looks there. The search finds each setting by its old words, and the sections are few.
- The estimate is rough. The line under the list says it is an estimate and offers the test.
