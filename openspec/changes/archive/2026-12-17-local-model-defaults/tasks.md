# Tasks: local-model-defaults

## 1. Measurements in the repo

- [x] 1.1 Add `docs/modelos-locais-medicoes.md`: the P3 measurements from report 05 §5.4 (model, size, quantisation, tok/s, RAM/VRAM, context, source), gaps marked "não medido" (design D5); link it from report 05 §5.4

## 2. Provisional defaults (Rust)

- [x] 2.1 Add `ProfileDefault` and `provisional_default` next to `CATALOG` in `local_models.rs`, documented as provisional until C4 (design D1)
- [x] 2.2 `profiles::pick_local` prefers an installed model that matches the profile's default (design D2)
- [x] 2.3 Tests in `profiles/tests.rs`: the default wins over size across Ollama and llama.cpp names; a near miss (2B, 14B) does not match; without a match the size rule holds; the user's choice still wins

## 3. Gateway models in the catalog (Rust)

- [x] 3.1 Add `providers::catalog_spec` with the makers fallback; use it in `supports_reasoning` and `custom_model` (design D3)
- [x] 3.2 Tests: `openai/claude-sonnet-5-5`, `openai/claude-haiku-5-5` and `openai/qwen3.8` reason; an unknown id does not; a native row is still used first

## 4. The PT-PT blind test kit

- [x] 4.1 Add `scripts/pt-pt-test/prompts.json` (16 prompts, five groups) and `ptpt_test.py` (`run`, `sheet`, `score`) with Python's standard library only (design D4); ignore `out/`
- [x] 4.2 Add `scripts/pt-pt-test/test_ptpt_test.py` with a fake OpenAI-compatible endpoint: answers recorded, the sheet hides model names, a seed reproduces the shuffle, the key maps back, scores add up per model
- [x] 4.3 Add `scripts/pt-pt-test/README.md` in Portuguese: how to run, score and record the result

## 5. Tracking

- [x] 5.1 track.md: C4 waits for the owner, with the kit's path; drop the R0 note on gateway models; plan row R5.1 in progress

## 6. Checks

- [x] 6.1 No new user-facing strings (nothing to translate); run the checks in CONTRIBUTING.md "Before you push", the kit's tests, and `bash scripts/openspec.sh validate local-model-defaults --strict`; all pass

## 7. Decision C4 (automated blind test, 2026-12-17)

- [x] 7.1 Run the kit on Qwen3.5-4B, Qwen3.5-9B, Gemma 4 12B and AMALIA-9B (Q4_K_M, llama.cpp b12977, thinking off); make `run` save each answer and resume after a failure (design D6)
- [x] 7.2 Add `ptpt_test.py markers`, a count of Brazilian Portuguese marks per answer, with tests in `test_ptpt_test.py`
- [x] 7.3 Grade the sheet blind with an LLM judge (claude-sonnet-5-5), twice with different shuffles, and record both readings, the agreement, examples and the decision in `docs/modelos-locais-medicoes.md`, marked as automated
- [x] 7.4 Equilibrado on this PC's tier becomes Gemma 4 12B, Qwen3.5-9B its alternative (`table.rs`); `provisional_default` becomes `profile_default`; tests follow
- [x] 7.5 DECISOES C4 decided; plan row R5.1 `[x]` (avaliação automática); track.md; drop "provisional" where it no longer applies
