# Tasks

## 1. Capture the stopping attempt

- [x] 1.1 Return the actual limit reason with the turn result and associate the window recorder ID and conversation with the task's last run. Verify Rust tests for successive attempts, no recorder, unverified answers, cancellation and errors, and ensure the registry never reports a limit as success.
- [x] 1.2 Document the optional identity fields, regenerate IPC types and test reading records without them. Verify the generated bindings and layer checks.
- [x] 1.3 Save the starting monthly allowance and turn spend using the existing monetary formatter. Translate the notice in all five languages and verify exact and estimated amounts after reload, changed allowances, no extra paid call, the monthly block and the agent link.

## 2. Present one outcome

- [x] 2.1 Reconcile the stopped task with its exact ended window attempt in the shared Activity model. Add tests for app chat and Code records, distinct attempts, matching titles, missing IDs, active approvals, terminal runs, confidential rows and the badge count.
- [x] 2.2 Show the reason on Today, Activity and the board using shared task text and accurate badge tooltips. Test the four reasons and unknown values; regenerate the catalog, update all five translations and run `npm run check:i18n`.
- [x] 2.3 Add and document a synthetic Linux restart journey. Reproduce the duplicate before the fix, then verify the single waiting row, the unchanged worktree, the saved cause and value, the renewed preview and one explicit Continue attempt. Save before and after images.

## 3. Verify across components

- [x] 3.1 Confirm reload behavior for time, steps and monthly allowance as well as cost; verify no auto-send and rerun cached-read, delegated-spend and concurrent Continue tests. Record results and any outstanding checks in the R13.4a plan row and track.md, without claiming post-merge success.
- [x] 3.2 Run `scripts/openspec.sh validate --all --strict` and the checks listed in CONTRIBUTING.md under Before you push. Record any unavailable checks.
