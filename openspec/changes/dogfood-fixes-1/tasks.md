## 1. Edits and file tools (D1–D3)

- [x] 1.1 `text_edits.rs`: matches, ambiguity with line numbers, miss hint (OpenCode, MIT), numbered snippet
- [x] 1.2 `fs_read` by line window, numbered; `fs_search` content by default; build folders skipped
- [x] 1.3 Failed edit labels in the transcript
- [x] 1.4 Command output keeps more of its end
- [x] 1.5 Tests: ambiguity refused and file unchanged, hint, snippet, numbered reads, content search, output cut

## 2. Stuck guard and limits (D4, D5)

- [x] 2.1 `cortex-kernel/stuck.rs`; `Steps::halted` and `Steps::over_budget` in the loop
- [x] 2.2 `limits.rs`: chat 24 steps, code task's `TurnLimits`; cost and time budget; last-step note
- [x] 2.3 Advanced setting "Limits of a code task's turn"
- [x] 2.4 Tests: nudge at the 3rd failure, stop at the 5th with a message; a spent budget makes the next step the last

## 3. Commands (D6, D7)

- [x] 3.1 `cortex-kernel/read_only.rs` strict parser and allowlist
- [x] 3.2 Grant in a task's sandbox; confined on this computer; Plan mode; background commands
- [x] 3.3 One Shell switch between Ligações and Settings
- [x] 3.4 Tests: adversarial commands; reading asks no card in a task and writing does

## 3b. Automatic (D12)

- [x] 3b.1 "Does it all" becomes "Automatic"; no Auto check in a code task; `automatic_reason` (outside the sandbox, publishing, no sandbox at all)
- [x] 3b.2 "Asks before editing" under advanced options
- [x] 3b.3 Tests: a sandboxed edit and `run` ask nothing; a push and a command outside the sandbox ask; without a sandbox, edits and commands ask

## 4. Worktree, model and prompt (D8–D10)

- [x] 4.1 `environment/seed.rs`: reflink clones of ignored build folders; setup dialog text
- [x] 4.2 The task keeps its model; header meter with model, tokens, cost
- [x] 4.3 Short code-task prompt
- [x] 4.4 Tests: seeding (only ignored folders, nothing half-copied), task model, header bar, prompt size

## 5. Caching (D11)

- [x] 5.1 Loaded tools at the end; Anthropic cache marker; cached tokens in usage
- [x] 5.2 Tests: tool order stays a prefix; only `anthropic/…` is marked
- [x] 5.3 Measure cached tokens on a second step with claude-haiku-5-5

## 6. Translations, trial and checks

- [x] 6.1 Translations in pt, es, fr, de, ar; glossary clean
- [x] 6.2 Second dogfooding trial (local/mistral-5-nano and Claude Opus), logged against the first
- [x] 6.3 Plan: R3.19
- [x] 6.4 CONTRIBUTING "Before you push", `scripts/check-network.py`, `LC_ALL=C generate-types.sh --check`, `openspec validate dogfood-fixes-1 --strict`
