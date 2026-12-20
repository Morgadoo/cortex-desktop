# Tasks: r14-code-isolation

## 1. The manual test of R1.4

- [x] 1.1 Fresh profile, two code tasks on two repositories, a local model: task A cannot read or list B's worktree; a sandboxed command cannot write outside A's worktree; "Permitir sempre" in A stays in A; Settings unchanged. Screenshots.
- [x] 1.2 Record the gaps: the background command (fixed here), the Shell off on a new profile, raw grant names, "Always allow" on a background card (R3.18)

## 2. A code task's background command asks in every mode (D1, D2)

- [x] 2.1 `cortex_kernel::approval::OUTSIDE_SANDBOX`; `runner.rs` adds it to the background command's risk in a code task and shows it on the card
- [x] 2.2 `approval-reasons.ts` lists the reason; translations in pt, es, fr, de, ar
- [x] 2.3 Tests: `background_tests.rs` ("Faz tudo" asks and says why; a scheduled run never starts one)

## 3. R1.4 without a model (D4)

- [x] 3.1 `isolation_tests.rs`: each task gets only its worktree; A cannot read, search or write B's; A's command cannot write outside its worktree; a grant in A is not B's, and the settings and B's scope do not change
- [x] 3.2 Plan: R1.4 and R1 done, R3.18 added; one line in `track.md`

## 4. Checks

- [x] 4.1 CONTRIBUTING "Before you push", `scripts/check-network.py`, `generate-types.sh --check`, `openspec validate r14-code-isolation --strict`
