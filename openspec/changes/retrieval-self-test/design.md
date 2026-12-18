## Context

Library search (`grounding/embeddings.rs → search_via`) ranks a library's passages by words (BM25, `cortex-retrieval`), by meaning (harrier, R5.6) when semantic search is on, fuses both by reciprocal rank (`fuse`, meaning first), and lets the Qwen3 reranker order a pool of four times the results asked for. Passages are 1 200-character windows over a document's stored text (`libraries/search.rs → passages`).

The JEPA analysis (§2 idea 2, §4) showed that a person's own headings and sections are two independent views of one subject, the paper's "good views", and that they measure search where a public set cannot. Idea 3 adds the rule that every test set carries its trivial baseline; idea 4 the margin as confidence; idea 8 the 8-bit vectors.

## Goals / Non-Goals

Goals: a label-free test a person can run on a library, and a developer can run before changing a model; the margin measured as a reason to skip the reranker; 8-bit vectors measured.

Non-goals: picking a model automatically; a new storage format; headings from OCR.

## Decisions

### D1. Pairs: heading → passages of its section, the heading cut out first

`self_test/pairs.rs` reads Markdown headings (ATX `#`–`######` with at most three spaces in; underlined headings when the line above is blank; nothing inside fenced code). It cuts every heading out of the text, then splits what is left with the library's own splitter (`passage_spans`, the same windows as `passages`, now also returning where each starts and ends). A section's answer is every passage that holds at least 100 characters of it (or half of a shorter section). Cutting *every* heading out, not only the asked one, keeps the passages the same for all questions.

Filters: at least `MIN_WORDS = 3` words (of two letters or more) outside the generic list; a section of at least 200 characters; headings that occur twice in the set are dropped (two right answers). Numbering ("2.1", "R9.16 —", "§4.") and inline markup are removed before counting. The generic list covers the six interface languages (en, pt, es, fr, de, ar) and names kinds of sections ("Introdução", "Notas", "Resumen", "Annexe", "Zusammenfassung", "مقدمة"), not function words: "Introdução ao sistema de pagamentos" stays a question; "Notas de rodapé" does not.

Alternatives: the analysis's rule (≥ 15 characters and a short prefix list) is close; words are what the task asks and read the same in every language.

### D2. Library text keeps its line breaks (finding while building)

`add_text` and `extract` collapsed all whitespace, so a stored document is one line and no heading survives: the in-app test would never find a question. Text is now tidied (`libraries::tidy`): whitespace collapsed within each line, at most one blank line in a row, no blank lines at the ends. BM25 tokens do not change; passages are cut at whitespace as before, and newlines count as one character, like the spaces they replace. The document preview and `read_document` show lists, tables and Docling's headings with their shape. One existing test asserted the collapsed text of a Word document; it now asserts the two lines.

Libraries indexed before this change keep their flat text (no migration before the first release): the advanced details then say they have too few headings. Adding the documents again, or a folder sync of a changed file, gives them headings.

### D3. Scores with the search's own parts

`measure_with` asks each question three ways and scores R@1, R@10 and MRR@10 (percent, one decimal):

- words alone: `Corpus::rank` over the test passages;
- meaning alone: cosine over vectors embedded for the test (headings with harrier's query instruction, passages as they are);
- search: meaning and words, each cut to `pool × WIDE`, fused by `embeddings::fuse` to `pool`, then `rerank_order` to the first 10. `pool` and `WIDE` are now named in `embeddings.rs` and used by `search_via` too, so the test cannot drift from the search.

The test embeds its own passages (they differ from the stored ones: no headings). In the app it is bounded to 1 000 passages and 60 questions (60 reranker calls), so it takes minutes, not an hour, on a processor; the developer fixture has no bound.

### D4. Local only, numbers only

`vectors()` embeds only when semantic search is on and `local::on_this_computer(base_url)` holds (built in, or localhost); the reranker counts only when `Reranker::here()`. Anything else is left out and the result says "words alone" (`model` is absent). A test asserts no call reaches a fake server when the settings point to another computer. `self-test.json`, beside `library.json`, holds `SelfTest`: counts, scores, the model's name, the margin's numbers and the date. It is written with `store::write_json`, sealed like the library when encryption at rest is on, and goes when the library is deleted.

### D5. Where it shows

Only with "Mostrar opções avançadas": a collapsed "Detalhes avançados" at the end of a library; opening it asks `chat_library_self_test_status` (how many usable headings, the minimum, the last result), so the page does not read every document on each render. With enough headings: one explanatory line, "Testar a pesquisa", and the result: "Encontra a secção certa nos 10 primeiros em X% dos casos (N títulos)", then "Só com palavras: Y%. Testado a <data>." Percent values are rounded to whole numbers. Fewer than `MIN_HEADINGS = 20`: a sentence with the count and the minimum, no button. Both commands are thin (`libraries_commands.rs`), `pub(crate)` so the public-function budget does not grow.

### D6. The margin as confidence

For every question the test keeps meaning's gap between its first two cosines. It reports the AUC of the gap for "meaning's first result is right", the first result's accuracy in the top and bottom thirds by gap, and, with the reranker, R@10 of search if the top third skipped the reranker and the share of reranking time that saves.

Decision rule (from the task): implement the skip, with the advanced setting "Saltar o reordenador quando a pesquisa está segura", only if the loss is under 1 point of R@10 on the developer fixture. The measured numbers and the decision are in `docs/modelos-locais-medicoes.md` ("Autoteste de recuperação (R9.16)"); Outcome (18/12, 100 reranked headings of the reports): skipping the reranker in the top third raised R@10 from 39.0 to 41.0 and saved 34.2 % of reranking time, so the skip is in. `embeddings::sure` holds the rule for library search and the self-test alike: harrier only (other models' cosines have other scales), gap at least 0.014 (the measured top-third threshold). The setting `skipSureRerank` defaults on and shows only with advanced options. The margin itself is a weak signal on headings (AUC 0.62, against 0.82 on SQuAD questions in the analysis); the gain comes mostly from the reranker not helping headings.

Low-margin results marked as unsure in the answer: decided against (AUC 0.58–0.62 measured). The reranker reorders after the margin is taken, so a low meaning margin does not say the final first result is wrong, and the model already sees each passage's score; a mark would be noise until a measurement on search's final order shows it earns its place.

### D7. 8-bit vectors: measured, not adopted

The developer test quantizes passage and question vectors on one scale (the largest magnitude of the passages maps to 127) and reports meaning alone with them, and the sizes per passage (4 bytes per dimension as `f32`, 1 as `i8`, and today's JSON). The stored format does not change now; the plan gets a follow-up row.

## Layers

`grounding/self_test` is in the grounding layer, beside `embeddings` and `libraries`, and uses only them, `retrieval`, `store` and `error`. The commands are in `chat/commands`. The page module is `webview/pages/app/pages/library-self-test.ts`, called by `pages/libraries.ts`.

## Approval and sandbox

The test reads only the library's stored text and calls only models on this computer that the person already set up; it runs no commands and lets no model act. It starts on the person's click.

## Risks / Trade-offs

- Headings are not questions: absolute values are low (the analysis saw 45.9 R@10 for harrier). The test compares configurations and models; the words-alone baseline beside it gives the number its meaning.
- A library mostly of PDFs has few headings until OCR (R9.11–R9.12) or Docling gives them; the page says so.
- On a slow processor the reranker part takes minutes; the button says so while it runs.

## Research

- JEPA analysis (18/12), §2 ideas 2–4 and 8, §4; its scripts `prep_data.py` (the same heading/section rule on the reports) and `analyze2.py` (margin, AUC, 8-bit).
- The paper: https://arxiv.org/abs/2610.39302 (views decide what an encoder keeps; paraphrases are not independent views).
