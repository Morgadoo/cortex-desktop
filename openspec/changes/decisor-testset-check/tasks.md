# Tasks: decisor-testset-check

## 1. Baselines and the held-out set

- [x] 1.1 `decisor/tests/baselines.rs`: length only and words only (TF-IDF), nearest-centroid helpers, and `Training`, which refuses held-out cases (D1, D3)
- [x] 1.2 `decisor/testset-heldout.json`: 68 new cases in matched-length groups, topic crossed with label, PT/EN/ES (D2)
- [x] 1.3 Tests: the held-out set is well formed (groups, lengths within 15%, no R5.11 state repeated); a held-out case cannot reach a fit; the training set of a held-out case is the R5.11 set; the baselines are computed on both sets and length alone stays at chance on the held-out set

## 2. Measurement

- [x] 2.1 `measure.rs`: every report on both sets shows the baselines; the harrier centroid reader (`CORTEX_MEASURE_HARRIER`) and its cascade with the generative reader (D4)
- [x] 2.2 Measure on this PC with the app's pinned `llama-server` b13382: length, words, Laya, the generative reader (Qwen3.5-4B) and harrier centroids, accuracy per question and latency p50/p95; delete the downloaded files

## 3. Decision and docs

- [x] 3.1 Decide by D5 and write it in `docs/modelos-locais-medicoes.md` and `docs/reports/DECISOES.md`; fill design D6
- [x] 3.2 Plan row R5.13 in `docs/plano-de-implementacao.md`
- [x] 3.3 The centroid tier passed D5: `DecisorModel::Vectors` and `decisor/vectors.rs` behind `LocalSource::fast`, learning from profile corrections with sums only, local only; setting option and UI note; strings in pt (tu), es, fr, de, ar; generated types (D6)
- [x] 3.4 Tests: the gap rule and thresholds; personal data and risk never answered; only sums stored; seeds are R5.11 cases and never held-out ones; nothing asked off this computer; the vectors choice reads with the generative model and never starts Laya; the UI choices and note
- [x] 3.5 Survey of other decision models and measurement of the eligible small ones ("Outros modelos de decisão", D7)

## 4. Checks

- [x] 4.1 Run the checks of CONTRIBUTING.md "Before you push", `LC_ALL=C scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate decisor-testset-check --strict`
