# Tasks: embeddings-harrier-reranker

## 1. Catalog and servers

- [x] 1.1 `local_models.rs`: `Kind::Reranker`; `harrier-oss-v1-0.6b` and `qwen3-reranker-0.6b` entries with pinned SHA-256; candle refuses served models; `serve_retrieval`; two more sidecars, stopped on exit and on delete; the download of a served retrieval model fetches the runtime (D1, D2)
- [x] 1.2 `sidecar.rs`: `Mode` and `ensure_with`; tests of the arguments per mode; the catalog test covers served retrieval entries

## 2. Retrieval

- [x] 2.1 `embeddings/local.rs`: the `LocalServer` seam and `Sidecars`; `embed_via` for served built-in models; width checks; harrier's query instruction; new defaults (D3, D4)
- [x] 2.2 `embeddings/space.rs`: `vectors.json`, `settle` and the rebuild; `dimension` in each cache; `semantic`, `index` and `qdrant` use it (D5)
- [x] 2.3 `embeddings/rerank.rs`: resolving the reranker (built-in or URL), the llama.cpp request shape, silent fallback without one (D4)
- [x] 2.4 `project_search.rs`: the space check and the width filter on its cache; reranking with a local reranker only (D6)
- [x] 2.5 Tests: dimension stored and rebuild on change; no mixed widths; rerank order against a fake server; fallback with no reranker; privacy (local embedding and reranking rules); Portuguese semantic search with fixed vectors (D9)

## 3. Interface

- [x] 3.1 `models.ts`: the `reranker` kind listed in the Built-in models card; presets for the built-in harrier and reranker; `node scripts/ui-strings.mjs`, translations (pt with "tu", es, fr, de, ar), `npm run check:i18n`; a screenshot of the card on :99
- [x] 3.2 After R5.5: the retrieval servers are registered with the manager (`Owner::Embedding`, `Owner::Reranker`, `Request::on_processor()`), on the processor

## 4. Checks

- [x] 4.1 The checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate embeddings-harrier-reranker --strict`
