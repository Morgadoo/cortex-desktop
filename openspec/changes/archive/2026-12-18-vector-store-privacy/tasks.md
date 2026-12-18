## 1. Where passages may go

- [x] 1.1 `embeddings/reach.rs`: `Reach`, `on_this_computer` over the Decisor's test, the activity-log record and the preview (design D1, D2, D7)
- [x] 1.2 `index_at` syncs only when Qdrant is reached; `qdrant::sync` sends only the libraries `Reach` lets go and records the copy first; `semantic` searches Qdrant for those and the cache for the rest, and the search's note says when Privado kept Qdrant out (design D1, D3, D5)

## 2. Library classification

- [x] 2.1 `Library.classification` (default `internal`, new libraries take the classification of new artifacts), `set_classification`, `readable` (design D4)
- [x] 2.2 The gate in `search_library`, `read_document` and `search_project`
- [x] 2.4 Search mode's answer filters library cards through the gate (design D8)
- [x] 2.5 The local API's `search_libraries` leaves confidential libraries out unless "Confidential libraries" is on (design D9)
- [x] 2.3 Commands `chat_set_library_classification` and `chat_vector_store_preview`

## 3. Window and strings

- [x] 3.1 The embedding card says what Qdrant receives, notes Privado under a Qdrant elsewhere, and confirms a switch to one once (design D6)
- [x] 3.2 The Libraries page's "Classification" menu and badge, and its description no longer says everything stays on the device
- [x] 3.3 Translate the new and changed strings into pt (with "tu"), es, fr, de and ar

## 4. Tests

- [x] 4.1 Rust: the local test covers loopback, `::1`, `localhost`, a LAN address, a `.local` name and a cloud URL; `Reach` for Privado and confidential libraries
- [x] 4.2 Rust, against a fake Qdrant reached at a non-local address: with Privado on it receives nothing and the search answers from here with the note, while the same address with Privado off receives passages; a confidential library's text and id never reach it and its passages are still found; a library made confidential is deleted there; a Qdrant here gets everything and no record; the activity log holds the host and count, no text
- [x] 4.3 Rust: a confidential library's document is refused to a cloud reader and read by a local one, which marks it; `readable` filters passages; a new library takes the classification of new artifacts

- [x] 4.4 Rust: Search mode's cards for a cloud reader drop a confidential library's and keep the rest; the local API's search leaves them out with its sentence, also when the library is named, and returns them once allowed

## 5. Checks

- [x] 5.1 Run the checks of CONTRIBUTING.md "Before you push", `LC_ALL=C scripts/generate-types.sh --check` and `openspec validate vector-store-privacy --strict`
