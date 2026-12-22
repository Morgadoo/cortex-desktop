## 1. Runner

- [x] 1.1 Case format, judged tree, sandbox, `--test` and `--prove` in `e2e/harness-bench/repo_eval.py`
- [x] 1.2 `--run` and `--report` with per-attempt records, resume and missing rounds
- [x] 1.3 Unit tests with a fake agent, run in CI

## 2. Cases

- [x] 2.1 Fifteen cases from merged commits in `repo-cases.json`, each proved with `--prove`

## 3. Documentation and checks

- [x] 3.1 Section in `docs/medir-o-agente.md`, plan row and `track.md` (no user-facing strings, so no translations)
- [x] 3.2 Checks from CONTRIBUTING.md "Before you push" that apply without a Rust build (no Rust source changes)

## 4. Pending: real models (spends money, needs the owner's authorisation)

- [ ] 4.1 With a built `cortex-desktop` and the providers configured, run and report:
  `python3 -B e2e/harness-bench/repo_eval.py --run --out <dir outside the checkout> --agent-bin src-tauri/target/debug/cortex-desktop --model <vendor/claude-haiku-5-5> --model <local/mistral-5-nano>`
  then `python3 -B e2e/harness-bench/repo_eval.py --report --out <dir>`

  Partly run on 2026-12-22 (Linux): both rounds with `openai/claude-haiku-5-5`, 30 of 30 attempts
  passed; results in `docs/medir-o-agente.md`. The local model was not run, so the task stays open.
