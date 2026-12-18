## Context

Semantic search (R5.6) caches each document's passage vectors next to its text. With `vectorStore = qdrant`, `embeddings::index_at` calls `qdrant::sync`, which upserts every embedded passage of every library (id, vector, and a payload with `library_id`, `document_id`, `passage` and `text`) to `qdrantUrl`, and `semantic` sends the question's vector to `/points/search`. Neither looks at Privado, at the address, or at any classification. Libraries have no classification; R5.10's gate (`chat/models/artifact_gate.rs`) covers artifacts and chats.

## Goals / Non-Goals

**Goals:** with Privado on, nothing about a library leaves for a vector store elsewhere; a confidential library never does; the person knows what a remote Qdrant receives before it receives it; every copy is in the activity log. A Qdrant on this computer behaves as before.

**Non-Goals:** encrypting the payload for Qdrant (it must read the vectors to search them), a per-document classification (a follow-up).

## Decisions

### D1. One decision, `Reach` (layer `grounding`)
`embeddings/reach.rs` holds `Reach::of(settings, private)`: `Here` (no Qdrant), `LocalQdrant` (Qdrant on this computer: every library), `RemoteQdrant` (elsewhere: libraries that are not confidential), `HeldBack` (elsewhere with Privado on: nothing). `Reach::now` reads Privado from the providers file, as every other Privado check does. `index_at` syncs only when `uses_qdrant()`; `qdrant::sync` sends only the libraries `sends()` lets go; `semantic` asks Qdrant only for those and searches the rest here. Pure, so tested without servers; the end-to-end tests use a fake Qdrant.

### D2. "On this computer" is R5.11's test
`reach::on_this_computer` calls `decisor::local::on_this_computer` (loopback IPv4 or IPv6, or the name `localhost`), the test the Decisor's local tier uses, so the two never disagree. The app's own servers listen on 127.0.0.1 and pass it.

**A LAN address is not on this computer.** A NAS or another PC on the network is a machine the person may not control alone (shared, or managed by someone else), the request crosses a network others can see (Qdrant's REST API is plain HTTP by default), and "Privado (no computador)" promises the computer, not the house. A name like `nas.local` cannot be told apart from a public name without resolving it, and resolving would itself be a request; `0.0.0.0` and IPv4-mapped addresses are not loopback either. The cost is one confirmation for a LAN Qdrant, and no Qdrant at all under Privado, where the search still works from the cache here. A person who wants a LAN Qdrant under Privado can run it behind a loopback tunnel.

### D3. Searching with part of the libraries here
With `RemoteQdrant`, the libraries in scope split in two: Qdrant searches the ones it holds (by explicit id, so the confidential ones are never named to it), and `nearest_here` scores the rest from the cache. Both scores are cosine similarities, so the lists merge by score and the best `k` stay. When every library in scope stays here, Qdrant is not asked at all, and the question's vector does not leave either.

### D4. Libraries get a classification
A field `classification` on `Library`, the envelope's enum, `internal` by default (missing in stored files reads as `internal`: no migration). New libraries take the classification of new artifacts (`privacy::new_artifacts`), as images read outside a turn do (private-image-reading D3), so a person who makes new content confidential keeps new libraries here too; that setting is the alternative to the default (owner rule), no new setting.

Keeping a confidential library off a remote store but letting a cloud model read it would make the word mean less than it does for an artifact. So the same gate filters library passages in the three tools a turn reads libraries with: `search_library` and `read_document` (now given the turn's gate), and `search_project` (the project's library). A local model reading them marks the chat confidential, as for an artifact. The Libraries page sets it from a "Classification" menu (the artifact menu's items) with the shield badge on the button. Search mode and the local API follow in D8 and D9: a gate closed on some paths only would be worse than none, since the person trusts the word.

### D5. A library that becomes confidential, or a Privado switch
A library made confidential drops out of `sync`'s "now" set, so the existing marker logic deletes its points from the remote collection at the next sync (a delete names ids only). While Privado is on nothing is sent at all, deletes included, and the marker is untouched; the next sync after Privado is turned off brings the store in line.

### D6. Confirming once
The window asks before saving when the store becomes a Qdrant elsewhere: Qdrant chosen when it was not, or a new address. `chat_vector_store_preview(url)` says whether the address is here (the backend's test, so the window never decides it), whether Privado is on, and how many libraries and passages would be copied and how many confidential libraries stay. Declining restores the saved choice. Saving again with the same address does not ask. There is no setting to skip it: it happens once per address.

### D7. Activity log
Before the first upsert of a sync to a Qdrant elsewhere, one `egress` entry with the tool `vector_store`: the address's host as its argument, the passage count in `messages`, and "N passages (text and vectors) of M libraries" as its detail. No text, no ids, no vectors. It is an `egress` because data leaves the computer, so the log's "cloud" filter shows it. A Qdrant on this computer records nothing, as a local model does not.

### D8. Search mode's answer
Search mode shows its cards to the person, on this computer, unchanged. "Answer from these" sends the cards to a model: `search_all::readable` now puts library cards through the gate as it already did chat cards (by the library the card names, the stricter when two share a name), so a cloud model gets no confidential library's passage and the error says which library was left out when nothing is left. The cards come from the window, so the check is done again in the backend.

### D9. The local API's MCP search
The local API answers clients on this computer, which is "here" by R5.11's test; but the client is another program (an editor, a coding agent) that usually sends what it gets to its own cloud model, and Cortex cannot see where. Treating it as here would let a confidential library reach the cloud through one hop; treating it as the cloud is the safe reading. Several answers are valid, so by the owner's rule the safe one is the default and the other is a setting: `search_libraries` leaves confidential libraries' passages out and says so in one sentence that names the setting; "Confidential libraries" in Settings → Local API (already an advanced section, off by default, five languages) lets them through for a person who knows the client is local. The rest of the API (`ask`, chat completions, tasks) does not read libraries.

## Risks / Trade-offs

- A LAN Qdrant gets no data under Privado (D2). Accepted: Privado means this computer.
- With part of the libraries here, a search reads their caches from disk, as the default store always does.
- Remote points already uploaded before this change stay until the next sync removes what may no longer be there; nothing deletes them while Privado is on. Said in the proposal.

## Follow-ups

- A classification per document, and the "Uploads" library from a confidential chat.
