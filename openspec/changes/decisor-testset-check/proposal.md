## Why

Roadmap phase **R5 (Modelos)**, package R5.13, from the JEPA paper analysis of 2026-12-18 (§2, ideas 1 and 3; "Platonic Representation Hypothesis" with JEPAs, arXiv 2610.39302). R5.11 (`decisor-laya`) chose the Decisor's default reader on a set of 72 labelled states. That analysis found the set can be answered by the length of the state alone: 53 of 72 by leave-one-out, more than Laya (42) and close to the generative reader (64). So the R5.11 comparison does not separate "understands the decision" from "measures the text". It also found that the risk of an action follows from its consequence, not its topic, and the set's risk cases do not test that.

The paper's lesson that applies here is a method rule ("independent views"): a test set must not share a surface cue with its labels, and every measurement must show the trivial reader that uses only that cue. The same analysis proposed a fast reader: one centroid per option over harrier's vectors (the embedding model the app already ships), to answer in a fraction of the generative reader's time.

## What Changes

- The Decisor's measuring test shows two trivial readers next to the real ones on every report: **length only** and **words only** (TF-IDF), each fitted the same way as the centroid reader.
- A **held-out set** of 68 new labelled states (`decisor/testset-heldout.json`), written fresh by another author: within each group the options' texts have matched lengths (±15%), sensitive topics appear in harmless states and the reverse, and risk comes from the action's consequence. Mostly European Portuguese, some English and Spanish. It is never used for fitting; a test asserts it.
- A **centroid reader on harrier vectors** in the measurement: one centroid per option, fitted on the R5.11 set only.
- A new measurement on this PC (Laya, the generative reader, the centroids and both baselines, on both sets, with latency and calibration), and a written decision in `docs/modelos-locais-medicoes.md` and `docs/reports/DECISOES.md`: whether the R5.11 default stands, and whether a centroid tier is worth building.
- A survey of other decision models (the Artificial Analysis Decision Index and small open ones), with the eligible small ones measured on the same sets (owner's request during the change).
- The centroids passed the rule written before measuring, so "Modelo do Decisor" gains an advanced option **"Rápido (vetores)"**: harrier centroids answer the routing questions when clearly sure, the generative reader everything else; it learns from the person's profile corrections keeping only per-option sums. In five languages. The default stays the generative reader.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `models/decisor`: the readers of the local tier are chosen on a held-out set, against trivial baselines.

## Impact

- `src-tauri/src/chat/models/decisor/`: tests (`tests/measure.rs`, new `tests/baselines.rs`, new `testset-heldout.json`) and the new reader (`vectors.rs`, hooks in `local.rs` and `routing.rs`).
- `src-tauri/src/chat/models/local_models/` (`DecisorModel::Vectors`, harrier's server for the Decisor), `settings/schema.rs`, the Decisor card in `webview/pages/app/core/this-computer.ts`, generated types, translations.
- `docs/modelos-locais-medicoes.md`, `docs/reports/DECISOES.md`, `docs/plano-de-implementacao.md` (row R5.13).
- Nothing changes for anyone who keeps the default; "Rápido (vetores)" is opt-in (design D5, D6).
- Platforms: the tests run the same on Linux, macOS and Windows; the measurement was taken on Linux.

## Out of scope

- Fine-tuning Laya or harrier, or training any encoder (the analysis rules it out).
- Kev-4B as a tier (R5.11 follow-up).
- Changing the calibration or the decision log.
- Downloading any model from the app: the measurement used files fetched outside the app and deleted afterwards.
