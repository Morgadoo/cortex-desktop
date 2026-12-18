## Why

Roadmap phase **R5 (Modelos)**, a privacy fix to the semantic search of R5.6 (report 05 §9, phase 3) under the rules of R5.8 (Privado) and R5.10 (classification, report 09 §6.1 and §6.6), found by a research agent on 18/12/2026.

With Qdrant chosen as the vector store, `qdrant::sync` copies the text **and** the vector of every passage of every library to the configured address, wherever it is. Checked in the code:

- **What is sent:** each passage's text, its vector, and the library and document ids, in every upsert; the question's vector in every search. True.
- **Privado:** nothing checks it; a Qdrant Cloud address receives everything with Privado on. True.
- **Confidential:** libraries have no classification at all (R5.10 covers artifacts and chats). No chat and no artifact reaches the vector store; but nothing lets a person keep a library off a remote store, or away from cloud models. True in effect.
- **Local or not:** the address is never checked. True.
- **Switching on with existing libraries:** the next index or search copies every embedded passage of every library at once, with no warning. True.
- **Labels hardcoded in English:** false. The card's strings are in the translation catalog and shown in five languages; the problem is what they say ("Qdrant (on your machine or Qdrant Cloud)" never says the text goes there, and the Libraries page says "Everything stays on this device").

Vectors are personal data too: embeddings can be inverted to text or translated to another model's space (vec2vec), so "only vectors" would not be safe either.

## What Changes

- **Privado on:** no passage text, passage vector or question vector goes to a Qdrant that is not on this computer. Searches use the vectors cached here, and the search's note says so in one calm sentence. A Qdrant on this computer works as before.
- **"On this computer"** is the test R5.11's Decisor uses for its local tier (`decisor::local::on_this_computer`: loopback or `localhost`). A LAN address is not on this computer.
- **Libraries get a classification**, as artifacts have (`internal` by default; new libraries take the classification of new artifacts). A `confidential` or `restricted` library is never copied to a Qdrant elsewhere, whatever the setting, and leaves it at the next sync if it was there; it is searched here and merged with Qdrant's hits. The same R5.10 gate keeps its passages from cloud models in `search_library`, `read_document` and `search_project`, so the word "Confidential" means the same as for an artifact. The Libraries page sets it from a "Classification" menu, with the shield badge.
- **Search mode and the local API:** Search mode's "answer from these" puts library cards through the same gate. The local API's MCP `search_libraries` leaves confidential libraries out unless an advanced setting, "Confidential libraries" (off by default), allows them: its client may hand them to a cloud model.
- **Honest wording:** the card says Qdrant receives the passages' text and vectors, that a Qdrant elsewhere is a copy on someone else's server, and what Privado and confidential libraries do. The Libraries page no longer says everything stays on the device.
- **Confirmation once:** switching to a Qdrant elsewhere (a new address, or Qdrant chosen again) asks first, naming the host, how many libraries and passages would be copied, how many confidential libraries stay here, and whether Privado holds it back.
- **Activity log (R6.11):** each copy to a Qdrant elsewhere is recorded before it leaves, as an `egress` entry (`vector_store`): the host and the number of passages and libraries, never the content.
- Strings in five languages.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `grounding/semantic-retrieval`: where passages may go when Qdrant is the vector store.
- `artifacts/classification`: libraries carry a classification read by the same gate.

## Impact

- New `src-tauri/src/chat/grounding/embeddings/reach.rs` (layer `grounding`): `Reach`, the local test, the activity-log record and the preview. `embeddings.rs` and `qdrant.rs` ask it.
- `libraries.rs`: `Library.classification`, `set_classification`, `readable`; `read_document` takes the gate. `turn/builtins` pass the gate to `search_library` and `read_document`; `project_search` filters its library passages.
- Two commands: `chat_set_library_classification` (libraries) and `chat_vector_store_preview` (settings). `search_all::readable` and `ApiServerSettings.confidential_libraries` with its row in the Local API card.
- Webview: the embedding card (`settings/models.ts`) and the Libraries page.
- No new dependency and no new network call: fewer requests leave than before.

## Out of scope

- A per-document classification, and marking the "Uploads" library from a confidential chat.
- No data migration: libraries kept before read as `internal`; a remote Qdrant keeps what it already holds until the next sync removes what may no longer be there.
- Linux, macOS and Windows behave the same; no platform code.
