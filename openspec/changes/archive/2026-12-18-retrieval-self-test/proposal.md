## Why

Roadmap phase **R9 (Hub pessoal)**, new package R9.16 `retrieval-self-test`, from the JEPA analysis of 18/12 (`.git/claude-tools/jepa/jepa-analysis.md`), §2 ideas 2, 3, 4 and 8 and §4. It depends on R5.6 (harrier and the Qwen3 reranker) and serves R9.15 (the mLateOn check) and any later change of model.

The analysis measured three things on this computer:

- On the public Portuguese set (SQuAD-pt) two embedding models are only 1.5 points apart, and word overlap alone scores 88.5 in R@10: a public set cannot tell models apart, nor say how search does on *this* person's documents.
- A label-free test built from the person's own documents separates them clearly: each heading is the question, and the passages of its section, with the heading removed, are the answer. On the project's reports harrier scored 45.9 R@10 and e5 29.7.
- harrier's margin between its first and second result is a good confidence signal (AUC 0.82): in the top third by margin the first result is right 96.4 % of the time, in the bottom third 40.8 %.

Today a person cannot tell whether semantic search helps their library, and a model change (R9.15) has no check on real documents.

## What Changes

- **A self-test on a library's own documents.** Pairs come from Markdown headings (`#` lines and underlined ones; Docling's output is Markdown). The heading is cut out of the text before it is split into passages, so it is never part of its answer. Headings need at least 3 words that are not generic ("Introdução", "Notes", …: a stop list in the six interface languages); sections under 200 characters and headings that repeat are left out.
- **Scores.** R@1, R@10 and MRR for words alone (BM25, the trivial baseline), meaning alone (embeddings), and library search as it runs now (both fused, then reranked when the reranker runs), with the same fusion and pool sizes as library search.
- **Local only, numbers only.** Models not on this computer are left out of the test and never called; the result (`self-test.json` beside the library) holds numbers, the model's name and the date, never text.
- **Where it shows.** With "Mostrar opções avançadas" on, a library gets "Detalhes avançados" with "Testar a pesquisa": "Encontra a secção certa nos 10 primeiros em X% dos casos (N títulos)", words alone beside it, and the date. The button is replaced by a sentence saying why when the library has fewer than 20 usable headings.
- **Library text keeps its line breaks.** Stored document text collapsed every newline, so no heading (nor list or table) survived import. Text now keeps its lines, with spaces collapsed within each line and at most one blank line in a row. The preview and `read_document` benefit too.
- **A developer test.** The repository's `docs/reports` Markdown is the fixture: words alone run in `cargo test`; `scripts/retrieval-self-test.sh` runs the full test with the real harrier and reranker (ignored by default: it needs the models) and prints the numbers kept in `docs/modelos-locais-medicoes.md`.
- **The margin as confidence, measured.** The test reports the margin's AUC, the first result's accuracy in the top and bottom thirds, and, with the reranker, how much R@10 search would lose and how much reranking time it would save if the top third skipped the reranker. The skip is implemented only if the loss is under 1 point of R@10 (design D6 records the decision).
- **8-bit vectors, measured only.** The developer test reports meaning-alone scores with the vectors stored at 8 bits, and the sizes; the storage format does not change (follow-up row in the plan).

## Out of scope

- Changing the stored vector format, or migrating libraries indexed before this change (their text has no line breaks; adding the documents again, or the next folder sync of a changed file, gives them headings).
- Headings from OCR (R9.11, R9.12 are not built yet) and PDF outlines.
- Using the self-test to pick a model automatically, or tuning fusion weights per library.
- Commit messages and diffs, file names and contents as further pairs (analysis §2 idea 2): later, if a project's code library needs it.

## Capabilities

### New Capabilities

- `grounding/retrieval-self-test`: the label-free self-test, its scores, where it shows, and the margin measurement.

### Modified Capabilities

- none (the library text change is described under the new capability, as it exists for it).

## Impact

- New: `src-tauri/src/chat/grounding/self_test.rs` with `self_test/{pairs,score,tests}.rs`; `webview/pages/app/pages/library-self-test.ts`; `scripts/retrieval-self-test.sh`.
- Changed: `grounding/libraries.rs` (`tidy`), `libraries/reading.rs`, `libraries/search.rs` (`passage_spans`), `grounding/embeddings.rs` (`pool`, `WIDE`), `commands/libraries_commands.rs` (two commands), `pages/libraries.ts`, a stylesheet, generated command lists, strings in five languages, `docs/plano-de-implementacao.md`, `docs/modelos-locais-medicoes.md`.
- Data: new `self-test.json` per library (numbers only). Library text keeps line breaks from now on. No migration (the app has no users yet).
- Platforms: Linux, macOS and Windows alike.
