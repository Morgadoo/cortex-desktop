# Tasks: decisor-core

## 1. Questions, tiers and heuristics

- [x] 1.1 Add `chat/models/decisor.rs`: `State`, `Question`, `Decision`, `Tier`, the `Choice` trait, `Answer<C>` and `Decisor` with `decide` and `ask` (design D1–D3); verified by the tests in 1.3
- [x] 1.2 Add `decisor/heuristics.rs` with the `Effort` choice and its heuristic from `router::route` (D2)
- [x] 1.3 Tests: a confident heuristic answers alone and no model is asked; a low-confidence heuristic falls through; with no tier answering the result is uniform and `Tier::None`; two questions keep their order

## 2. Calibration

- [x] 2.1 Add `decisor/calibration.rs` (MIT notice in its header): apply, temperature fit, bias fit, binomial CDF and automation threshold (D6); add the privatemode-decisions notice to `THIRD-PARTY-NOTICES.md`
- [x] 2.2 Tests on synthetic data: an overconfident model gets T > 1 and lands near its accuracy; a favoured option gets a negative bias; the threshold keeps the error bound, is absent with few labels and is "never" when every level fails

## 3. Local tier

- [x] 3.1 Add `decisor/local.rs`: `LocalSource`, `LocalEndpoint`, the token-id probe with its cache, the request (question first, prefill, grammar, logprobs) and the read by id with the option-mass check (D4)
- [x] 3.2 Add `Sidecar::serving()` and `SidecarSource`, which never starts or swaps a server
- [x] 3.3 Tests against a fake llama-server (axum): ids read by token id, not text; masking and renormalising; low option mass falls through; a server without ids or `/tokenize` is unavailable; the request carries the grammar and the prefill

## 4. Cloud tier

- [x] 4.1 Add `decisor/cloud.rs`: `CloudModel`, its rig implementation, `CLOUD_MODEL` (Haiku 5.5), the JSON prompt and the reply parser (D5)
- [x] 4.2 Tests: the cloud answers when the local tier is unavailable; an unreadable reply gives no answer; no cloud model means no cloud call

## 5. Decision log

- [x] 5.1 Add `decisor/log.rs`: the sealed `chat/decisor-log.json`, `record`, `label`, `refit`, the cap (D7); `Decisor::recording_to` records and reads the calibration
- [x] 5.2 Tests: round trip of a decision and its correction; the state's text is not in the file; refit from labelled entries changes the calibration the next decision uses
- [x] 5.3 `docs/architecture.md`: the new file under `models/`; track.md and the plan row R5.7 in progress

## 6. Checks

- [x] 6.1 No new user-facing strings (nothing to translate); run the checks in CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate decisor-core --strict`; all pass
