# Proposal: embeddings-harrier-reranker

## Why

Roadmap phase **R5 (Modelos)**, package R5.6. Report 05 §9 phase 3 ("trocar MiniLM por harrier-0.6b (exige re-indexar; guardar a dimensão no índice) e adicionar Qwen3-Reranker-0.6B"), §3.5 (harrier-oss-v1-0.6b, MIT, 69.0 on MMTEB v2, Portuguese listed, 1024 dimensions, queries carry an "Instruct: …\nQuery: …" prefix; Qwen3-Reranker-0.6B, Apache-2.0, the safe default reranker) and §6.4 (embeddings and reranker on the processor for queries). The canonical vision fixes "embeddings = harrier-oss-v1-0.6b".

Today the built-in embedding model is MiniLM L6: English only, 256 tokens. A Portuguese library is found by keywords and barely by meaning. Vectors are cached per model, but nothing records their width, so a server that changes model under the same name would mix vector widths in one ranking. R5.2 (merged) gave the app a managed `llama-server`; it can serve embeddings (`--embedding`) and reranking (`--reranking`) too.

## What Changes

- **harrier-oss-v1-0.6b is the default embedding model.** It is a built-in model (`base_url` = `builtin`) served by its own managed `llama-server` with `--embedding --pooling last`, reached through llama.cpp's OpenAI-compatible `/v1/embeddings`. Queries get harrier's retrieval instruction; passages go as they are. Semantic search stays off until the user turns it on; MiniLM (candle) and any OpenAI-compatible server keep working.
- **Qwen3-Reranker-0.6B is the default reranker**, served by a second managed `llama-server` with `--reranking`, through `/v1/rerank` (Jina shape). It reranks library search and `search_project` after BM25 and embeddings, when it is downloaded. When it is not, or the runtime is missing, the current ranking stands, with no note. A reranker URL set by the user works as before.
- **A small seam for local servers:** retrieval asks a `LocalServer` trait for the endpoint of a built-in retrieval model; the app's implementation is the managed sidecar, tests use a fake.
- **The vector index records its model and dimension** (`chat/index/vectors.json`, and each cache file). When either changes, every stored vector (libraries' caches, projects' caches, the Qdrant marker) is deleted and rebuilt on the next search. A vector of another width is never read or ranked.
- **Catalog entries** for both models with their GGUF files and pinned SHA-256, downloaded through R5.2's verified download path from Settings → Providers → Built-in models. A new model kind, `reranker`, listed under the embeddings in that card. New strings in five languages.
- Both retrieval servers run on the processor (`--n-gpu-layers 0`), as report 05 §6.4 places them for queries. GPU placement is R5.5's.

## Capabilities

### New Capabilities

- `grounding/semantic-retrieval`: the default local embedding model and reranker, how they are served, the index's model and dimension and its rebuild, the fallback without a reranker.

### Modified Capabilities

- `projects/project-search`: an added requirement: results are reranked by a reranker on this computer when there is one.

## Out of scope

- Moving the GPU between models, unloading idle servers (R5.5, the GPU memory manager).
- The per-hardware catalogue (harrier-oss-v1-270m for 4–8 GB computers: R5.4).
- The NPU (C6: later).
- Reranking or embedding tool descriptions differently (`turn/engine/handlers/ranking.rs` keeps its in-memory cache by model).
- Data migrations: none (goal.md). Old caches are dropped and rebuilt.

## Impact

- `src-tauri/src/chat/grounding/embeddings.rs`, new `embeddings/space.rs`, `embeddings/rerank.rs`, `embeddings/local.rs`, `embeddings/qdrant.rs`, `grounding/project_search.rs`.
- `src-tauri/src/chat/models/local_models.rs` (catalog, `Kind::Reranker`, two more sidecars), `local_models/sidecar.rs` (a launch mode), `local_models/downloads.rs` (runtime fetched with a retrieval model).
- `webview/pages/app/settings/models.ts`, `src-tauri/i18n/*.json`.
- Platforms: Linux, macOS and Windows alike; where `llama-server` has no pin (macOS x86_64) the built-in retrieval models are unavailable and search falls back as above.
