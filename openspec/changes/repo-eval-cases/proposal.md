## Why

R13.1a gave the headless code task and its `report.json`, and `e2e/harness-bench/` runs public benchmarks in containers. Neither answers "did this change to our agent make it better or worse on our own code?": there is no fixed set of tasks from this repository, no check that the candidate cannot rewrite, and no way to tell a failed round from one that never ran.

Roadmap phase: R13 (package R13.1b `repo-eval-cases`), from the 19/12 plan review §5, item 9, and `docs/roadmap-agentes.md` §3.0.

## What Changes

- A runner, `e2e/harness-bench/repo_eval.py`, that runs a code agent on historical tasks of this repository and judges the result with a test and a command pinned by the evaluator.
- `--test` judges a candidate tree in a Bubblewrap sandbox: no network, no home folder, read-only tree, time limit, whole process tree ended.
- Fifteen pinned cases in `e2e/harness-bench/repo-cases.json`, each proved to fail on the parent commit and pass with the historical fix (`--prove`).
- One record per attempt (diff, exit codes, tokens, cost, time, failures) and a report over case × model × repetition that names every missing or unusable round. Two repetitions per model by default; models are only those passed on the command line.
- Unit tests with a fake agent, run in CI.

## Out of scope

- Running real models (a pending task with the command; it spends the owner's money).
- Changes to the Rust headless code task or to its `report.json`.
- macOS and Windows: the sandbox is Bubblewrap (owner decision of 22/12: Linux only).
- The everyday suite (R13.2), the dogfood routine (R13.3) and the public benchmarks' runner.
