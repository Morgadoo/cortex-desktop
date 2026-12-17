# Design: embeddings-harrier-reranker

## Context

`master` at `fb273ece` (R5.2 merged):

- `grounding/embeddings.rs` (layer 1): `EmbeddingSettings` (`chat/embeddings.json`), `embed()` (candle for `builtin`, else an OpenAI-compatible `/embeddings` through rig), per-document vector caches `<doc>.<model>.vec.json` keyed by model, reciprocal rank fusion, an optional reranker at a user-set URL (`/rerank`, Cohere/Jina/TEI shapes), and Qdrant as an optional vector store (`embeddings/qdrant.rs`, one collection per model).
- `grounding/project_search.rs` (R4.5): ranks a project's chats by BM25 and, with embeddings, by meaning; caches message vectors per project (`chat/index/project-vectors/<project>.json`); a chat whose model runs on this computer is only sent to an embedding model that does too.
- `models/local_models.rs`: `CATALOG` of `Entry { files: [ModelFile { sha256 }] }`, verified downloads (`downloads.rs`), and `sidecar::Sidecar`, one supervised `llama-server` for one model, in `LocalModels` (the module's one process-wide state).
- `src-tauri/crates/cortex-store/src/index.rs` is the conversation index; it holds no vectors. "The index" for this change is the vector caches above.

## Decisions

### D1. Built-in retrieval models are catalog entries served by llama-server

Two entries in `CATALOG`:

| id | kind | file (saved as `model.gguf`) | size | SHA-256 |
|---|---|---|---|---|
| `harrier-oss-v1-0.6b` | `Embedding` | `mradermacher/harrier-oss-v1-0.6b-GGUF` / `harrier-oss-v1-0.6b.Q8_0.gguf` | 639 448 320 B | `ba2c9408…53e4` |
| `qwen3-reranker-0.6b` | `Reranker` (new) | `ggml-org/Qwen3-Reranker-0.6B-Q8_0-GGUF` / `qwen3-reranker-0.6b-q8_0.gguf` | 639 153 184 B | `22c9979c…9a48` |

Report 05 gives no checksum; the pins are Hugging Face's large-file records (as R5.2 pinned the others). Microsoft publishes no GGUF of harrier; the Q8_0 of `mradermacher` (a widely used converter) is the one pinned, and Q8 is what report 05 §6.4 budgets. R5.4 may swap it when it builds the per-hardware catalogue. The reranker is llama.cpp's own conversion (`ggml-org`), which carries the rerank head and template.

An entry whose files include `model.gguf` and whose kind is `Embedding` or `Reranker` is a *served* retrieval model: candle never loads it (`embed_texts` refuses it), and downloading it also fetches the `llama-server` runtime, as a chat model's download does. `Kind::Reranker` is a closed-set value on both sides of IPC (`'reranker'` in `models.ts`).

### D2. Two more sidecars, with a launch mode

`Sidecar` runs one model. Chat, embeddings and reranking are used together (a chat turn searches its library), so each gets its own: `LocalModels` gains `embed_sidecar` and `rerank_sidecar` (fields, no new `static`). `shutdown()` and deleting a model stop all three.

`Sidecar::ensure_with(binary, dir, model, Mode)`; `ensure` is `ensure_with(…, Mode::CHAT)`. `Mode { ctx, flags }`:

- Chat: `--ctx-size 32768`, no extra flags (as today).
- Embedding: `--ctx-size 4096 --embedding --pooling last --batch-size 4096 --ubatch-size 4096 --device none`. An input must fit in one micro-batch; project messages are cut at 4 000 characters and library passages are shorter, so 4 096 tokens holds any of them. Last-token pooling is harrier's (its `1_Pooling/config.json`), stated rather than trusted to the conversion.
- Reranker: `--ctx-size 4096 --reranking --batch-size 4096 --ubatch-size 4096 --device none`.

`--device none` keeps both on the processor (`--n-gpu-layers 0` is not enough: llama.cpp still offloads large batches to a Vulkan device, which made a one-line query take 25 s instead of 0.3 s on this PC's integrated GPU, measured in the app run), where report 05 §6.4 puts query-time retrieval; it leaves the GPU to the chat model and to R5.5, which owns the rule of one owner of GPU memory. A smaller context than chat keeps each server's KV cache under ~0.5 GB. Both are registered with R5.5's manager as `Owner::Embedding` and `Owner::Reranker` through `Request::on_processor()`: the manager knows every local model, places them on `Placement::Cpu` (the sidecar adds `--device none --n-gpu-layers 0`), and they never unload another owner's model.

`local_models::serve_retrieval(id) -> Result<Option<Endpoint>>`: `None` when the model is not downloaded or no `llama-server` binary is on this computer (`runtime::locate`, no network at search time); else the sidecar for its kind, started if needed.

### D3. The seam: `LocalServer`

`grounding/embeddings/local.rs` defines

```rust
pub(crate) trait LocalServer: Send + Sync {
    fn endpoint<'a>(&'a self, model: &'a str) -> BoxFuture<'a, Result<Option<Served>, ChatError>>;
}
```

with `Served { base_url, key }`. `Sidecars` is the app's implementation (calls `serve_retrieval`); tests pass a fake that points at an axum server. Everything that embeds or reranks goes through `embed_via(local, …)` / `rerank::resolve(local, …)`; the public paths use `Sidecars`.

### D4. Settings and the default

`EmbeddingSettings::default()`: `enabled: false`, `base_url: "builtin"`, `model: "harrier-oss-v1-0.6b"`, `rerank_url: "builtin"`, `rerank_model: "qwen3-reranker-0.6b"`, `vector_store: "local"`. Semantic search stays off until the user turns it on, so a new install sends nothing anywhere. Saved settings keep what they say (no migration).

`embed()` with `builtin`: a served model goes to its sidecar's `/v1/embeddings` through the same OpenAI-compatible client as any server; MiniLM stays on candle. Not downloaded → the error says to download it, and search answers by keywords with the existing note.

Every answer is checked: one vector per text, all of one non-zero width. Otherwise the call fails (no ragged batch is stored).

Queries to a harrier model (`model` contains `harrier`, so a user-run server with that alias gets it too) are sent as `Instruct: Given a web search query, retrieve relevant passages that answer the query\nQuery: <q>` (the model card's retrieval instruction); passages go plain.

Reranking with `rerank_url = "builtin"`: the sidecar's `/v1/rerank` with `{model, query, documents, top_n}` only. llama.cpp chooses the Jina or TEI format by which key carries the documents, so the request carries `documents` alone and reads `results[{index, relevance_score}]`. A user-set URL keeps today's request (both keys, for TEI). Built-in reranker not downloaded, or no runtime → no reranking and no note (the current ranking stands). A reranker that was there and failed → the current ranking and the existing note.

### D5. The index's model and dimension

`grounding/embeddings/space.rs`: `chat/index/vectors.json` = `{ model, dimension }`. `settle(config_dir, model, dimension)` compares; when it differs (or is missing) it deletes every stored vector first, then writes the new pair:

- each library document's `*.vec.json`;
- `chat/index/project-vectors/`;
- the Qdrant sync marker, so the collection is re-sent; `qdrant::ensure` recreates a `cortex_<model>` collection whose width differs (it is Cortex's own, filled from the local cache) instead of failing.

Each cache file also stores `dimension`; `read_cache` and the project cache accept a file only when the model and the dimension match and every vector has that width. Old files (no `dimension`) are rejected and rebuilt.

Where the width is learnt: a search always embeds the query first, so `semantic()` and `project_search` call `settle` with the query's width before reading any cache. `index()` (the "Embed documents now" button) takes the width from `vectors.json` when the model matches, else embeds a one-word probe. If a batch comes back at another width mid-index (the server's model changed under the same name), it settles the new width and starts over once.

Concurrency: two searches at once may both settle; the deletions are idempotent and the width check on every read means a stale file is never ranked, only re-embedded.

### D6. Reranking in project search

After the per-source fusion, the top 24 candidates are reranked (texts cut to 2 000 characters) and the first 8 kept. Only a reranker on this computer is used (`builtin`, or a URL on localhost / 127.0.0.1 / ::1): candidates include messages of chats whose model runs here, the notebook and decisions, and none of that goes to a reranker elsewhere. A remote reranker still reranks library search, as today. The embedding privacy rule is unchanged; `builtin` counts as this computer for both.

### D7. Layers

All in layer 1: `grounding/embeddings/{local,space,rerank}.rs`, `grounding/project_search.rs`, `models/local_models.rs` and `local_models/{sidecar,downloads}.rs`. New items are `pub(crate)` or narrower.

### D8. Approval and sandbox

No command, file read or model action is added. The two servers are R5.2's sidecar with fixed arguments (127.0.0.1, a per-start key, `--offline`, scrubbed environment); the files are verified against pinned checksums. Search sends passages only to servers on this computer or to the ones the user set.

### D9. Testing

- `space`: the model and dimension are stored; a model change or a width change deletes the caches and rebuilds; a cache of another width is not read.
- No mixed widths: a ragged answer fails; after a width change every cache on disk has the new width.
- Rerank ordering against a fake `/v1/rerank` through the `LocalServer` seam; the request carries `documents` and not `texts`.
- Fallback: no reranker downloaded → keyword/semantic order, no note.
- Privacy: `builtin` counts as local; a local chat's messages are not sendable to a remote embedding model; project search does not call a remote reranker.
- Portuguese semantic search: a fake `/v1/embeddings` returns fixed vectors by keyword; "Como cancelo a assinatura?" finds the passage about "denunciar este acordo" that shares no word with it; the query carries harrier's instruction and the passages do not.
- Sidecar arguments per mode; the catalog test covers served retrieval entries.

## Risks / Trade-offs

- [The harrier GGUF is a community conversion] → pinned by checksum; a bad conversion shows as poor ranking, not as a security issue; R5.4 can swap the file.
- [Three `llama-server` processes] → the retrieval ones are small (~0.65 GB each on the processor) and start only when their model is downloaded and a search needs it; unloading idle ones is R5.5's.
- [Rebuilding re-embeds everything after a model switch] → the price of never mixing widths; acceptable while there are no users (goal.md).
