# Tasks: retrieval-self-test

## 1. Plan

- [x] 1.1 Proposal, design, spec, tasks; plan rows R9.16 and R9.17 (8-bit vectors, follow-up); `openspec validate retrieval-self-test --strict`

## 2. The self-test

- [x] 2.1 `libraries::tidy`: library text keeps its line breaks (D2); `passage_spans` beside `passages`; `embeddings::pool` and `WIDE` used by `search_via`
- [x] 2.2 `self_test/pairs.rs`: Markdown headings (ATX, underlined, not in code), headings cut out, numbering removed, stop list in six languages, minimum words and section length, repeated headings dropped, even cap (D1)
- [x] 2.3 `self_test/score.rs`: first right rank, R@1, R@10, MRR, AUC, top third, 8-bit round trip
- [x] 2.4 `self_test.rs`: words alone, meaning alone, search (fusion and reranker as library search); local-only models; `self-test.json` with numbers only; `status` and `run` (D3, D4)
- [x] 2.5 Commands `chat_library_self_test_status` and `chat_library_self_test`; `generate-commands.py`

## 3. Where it shows

- [x] 3.1 `pages/library-self-test.ts` and the advanced details in `pages/libraries.ts`, loaded when opened (D5); styles
- [x] 3.2 Strings in pt (tu), es, fr, de, ar; `npm run check:i18n`

## 4. Measure

- [x] 4.1 `scripts/retrieval-self-test.sh` and the ignored developer test on `docs/reports` with the real harrier and Qwen3 reranker
- [x] 4.2 Margin: AUC, accuracy by third, R@10 lost and reranking time saved if the top third skipped the reranker; decide the skip by the 1-point rule (D6)
- [x] 4.3 8-bit vectors: recall and sizes (D7)
- [x] 4.4 Numbers in `docs/modelos-locais-medicoes.md`

## 5. Tests

- [x] 5.1 Pairs (heading excluded, stop list, minimum length, repeats, cap); arithmetic on a tiny fixture; no call to models on another computer; built-in models measured through the local seam; numbers only on disk and too few headings; the reports fixture on words alone in `cargo test`; `tidy`

## 6. Verify

- [x] 6.1 App check on its own Xvfb: a library with Markdown documents, advanced details, "Testar a pesquisa", too few headings
- [x] 6.2 CONTRIBUTING "Before you push", `generate-types.sh --check` (LC_ALL=C), `openspec validate retrieval-self-test --strict`
