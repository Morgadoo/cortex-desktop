Groups 1 to 4 change nothing a person sees. Group 5 waits for the owner's answer about work without isolation (`track.md`). One commit per group or caller. Update a test that asserts a changed behaviour in the commit that changes it, naming the requirement; delete none.

## 1. Record today's answers

- [ ] 1.1 Add `turn/tools/policy_tests.rs`: a table of calls (every row of the design's table) by surface (Chat, Code task, Code folder, routine, worker, CLI), with today's verdict and a counting fake for each destination. Mark the rows that this change alters.
- [ ] 1.2 Add the twenty-step fixture (read, edit, tests, script, `run_code`, background command, named delete, commit) for a Code task with bubblewrap, and count its cards and time as the baseline. Skip with a message, not a pass, where bubblewrap cannot run.

## 2. The decision

- [ ] 2.1 Add `cortex-kernel/src/approval/decide.rs` with `Facts`, `Verdict`, `Keep` and the rules in the order of D3, not yet called.
- [ ] 2.2 Test every combination of the enums for these properties: nobody present never gives Ask; `Outside`, `Protected`, `Unknown` and `Act` never run without the matching `Held`; adding `raised` or removing something from `Held` never loosens the verdict; Plan only reads.

## 3. The facts

- [ ] 3.1 Add `turn/tools/facts.rs`. Move the command and path reader of `code_auto` behind it as a classifier, with its tests. Add a test that fails when a name in `builtins::NAMES`, the handler table or a bundled connector has no effect.
- [ ] 3.2 Classify hand-added servers' tools as `Unknown`, whatever their hints. Decide each note built-in by whether the app can undo it, and record the answer in the table in `design.md`.
- [ ] 3.3 Report the real `Place`, including the network setting, and pin isolated calls with `isolated_only`. Test a sandbox that disappears between decision and execution: nothing runs on the host.

## 4. Scope read on every call

- [ ] 4.1 Add `scope::current` (folders, agent rules, network, grants) and look up grants by owner chat. Test that a worker uses its parent's grant and leaves none in its own chat.
- [ ] 4.2 Add the `without_isolation`, `site:` and `machine:` grants with plain names in Settings → Privacy, recorded on grant and revoke. Test that an unreadable file grants nothing and that no tool can write one.
- [ ] 4.3 Decide again after the card and before dispatch. Test revoking a grant, a folder and an agent rule during a turn, while a card waits, and in a worker.
- [ ] 4.4 Stop a chat's background commands when its `without_isolation` grant is revoked. Test that another chat's keep running.

## 5. Move the callers, one commit each

- [ ] 5.1 Connectors: `execute_with` and `execute_from_frame` through `tools::admit`. Remove `needs_approval*` and `mode_approves`.
- [ ] 5.2 Code: `run_code`, `make_animation` (after `fix/animation-isolation`), the task's `run` and `terminal_start`. Remove `code_gate`, `start_gate` and `automatic_reason`. Test the missing-isolation card in a task and in a Code folder: one card for edits and commands, then `git push` still asks.
- [ ] 5.3 Deletes: run only with the task's isolation and a saved restore point. Test a failed restore point, a wildcard, the worktree's root and a Code folder.
- [ ] 5.4 Websites: `browser_act` and web requests that are not GET ask per site. Check the address and Private mode before the card and the host before each step, and record what `browser_view` and `browser_act` show as web content. Test with a local server that counts submissions: zero before the answer and after a redirect to another site.
- [ ] 5.5 Machine: input on a networked machine needs the chat's permission. Test an intent that says too little, none, and an accurate one, with and without it.
- [ ] 5.6 Other built-ins: `confirm_change`, `delete_todo`, video evidence and the tools with their own card. Remove `change_gate`.
- [ ] 5.7 Agent "ask first", Decisor, reviewer and untrusted content feed `raised` on one card. Remove the default model check. Test that an "ask first" card also shows a boundary reason and that no second card follows.
- [ ] 5.8 External agents' `permit`, `waits_on_user` and `remote_approval::irreversible` use the same reasons. Test that `Always` from the app, the messenger and the Activity page counts as once when nothing may be kept.

## 6. Nobody there

- [ ] 6.1 Derive mode and presence for routines, messengers, evaluations, `-p` and `-p --code`, reading "Allow changes" before each call. Keep sending and acting on websites as "Allow changes" permits today; refuse paying, publishing and unknown effects. Test each with zero contacts at the destination, and that the reason says nobody could approve.
- [ ] 6.2 Keep `--unattended-container` as a value only the CLI can pass. Test that a request from the window and a stored setting cannot set it.
- [ ] 6.3 Test the order with R5.10b and R6.11b: after a confidential read or without a receipt, an allowed call is still refused.

## 7. What the person sees

- [ ] 7.1 Add the missing-isolation and website cards, the grant names and the advanced setting "When work cannot be isolated". Run `npm run i18n:catalog`, translate into pt (tu), es, fr, de and ar, and run `npm run check:i18n`.
- [ ] 7.2 Add journey steps with the stand-in model: twenty steps with zero cards; missing isolation with one card; a push declined with nothing sent; a revoke during a turn. Take before and after images in light and dark.

## 8. Close

- [ ] 8.1 Compare the table in 1.1 with the new verdicts. Every difference must match a requirement here. Compare the time of the twenty steps with the baseline.
- [ ] 8.2 Update `docs/architecture.md`, `docs/network.md` (what an allowed site or program can still do) and `DECISOES.md`. In the plan, add R13.8a2 `automatic-scope-unattended` before R13.8b and make R13.8b depend on it. Record deferred macOS and Windows checks in `track.md`.
- [ ] 8.3 Request a security review of the whole diff by someone who did not write it.
- [ ] 8.4 Run `scripts/openspec.sh validate --all --strict` and the checks in CONTRIBUTING.md under "Before you push", including the code and everyday journeys.
