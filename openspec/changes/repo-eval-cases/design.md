## Context

`cortex-desktop -p --code <repo> --task-file <file> --model <m> --output-dir <dir> --keep` (R13.1a) runs one code task in a throwaway worktree and writes `report.json` with `ending`, `exit_code`, call counts, tokens, `cost`, `priced_cost`, `seconds`, a diff cut at 20,000 characters and the steps. `e2e/harness-bench/` is Python standard library plus shell. `e2e/cortex-benchmark/` (branch `feat/progressive-bench`, reference only) shows the style followed here for a versioned task set with a content hash and fixed reason codes.

The new module is a script under `e2e/harness-bench/`; it is outside the app's layers (`docs/architecture.md`) and imports nothing from it.

## Decisions

### The evaluator owns everything that judges

A case pins full commit ids (`parent`, `fix`), the request, the evaluator's test files (taken from `fix`), the command, and the minimum number of tests that must pass (counted on the historical fix). The judged tree is built by the runner, not taken from the candidate:

1. start from `parent`;
2. take the candidate's changed files, read as a Git tree by the runner's own bare clone, index and configuration, so the candidate's `.git`, hooks and filters are never used;
3. restore from `parent` every path that decides how tests run (`package.json`, lock files, `tsconfig*.json`, the test runner script, anything under `node_modules`), and write the evaluator's files from `fix` last;
4. extract with `tarfile`'s `data` filter, which refuses links that leave the tree.

A candidate that touched one of those paths is recorded as such; its edit is not judged.

### Sandbox

The command runs under `bwrap --unshare-all --die-with-parent --new-session --clearenv`: the system folders read-only, the tree and `node_modules` read-only, a size-limited tmpfs for `/tmp` and `HOME`, no network and no host home. The runner keeps only the tail of the output, ends the process group at the time limit, and the PID namespace ends every descendant. With no usable Bubblewrap the round is unusable; nothing runs outside it. Nothing asks a person: the command is the evaluator's, fixed in the case.

The candidate's code runs in the same process as the test, so code written to forge the test output could pass. Requiring the historical number of passing tests catches the plain forms (an early `exit(0)`); the stored diff is there for review. A separate-process verifier is not attempted.

### The candidate's repository

The agent works in a new one-commit repository made from `git archive parent`: no history, so the fix cannot be read from Git. It can still read other folders of the computer as far as the headless task's own sandbox allows, including a checkout of this repository. For blind results run the evaluation on a computer or account without one; the record keeps the agent's steps for checking.

### Attempts and missing rounds

`--run` needs one `--model` per authorised model; there is no default. It writes `plan.json` (cases, their hash, models, repetitions) and one `attempt.json` per round, atomically, and never repeats a round that already has one, so a resumed run spends nothing twice. `--retry` repeats only unusable rounds, and the totals keep what the earlier try spent. An agent that ends with exit 1 (settings) or 2 (model or network), or a sandbox that cannot start, is unusable, not a failed case. `--report` lists every round of the plan as passed, failed, unusable or missing, and exits 1 while any is unusable or missing.

### Rust cases

A Rust case compiles candidate code (build scripts included) inside the same sandbox, offline, with the Cargo registry and toolchain read-only and a target folder of its own per judgement. It is slow, so only a few cases need it, marked `"needs": "rust"`.
