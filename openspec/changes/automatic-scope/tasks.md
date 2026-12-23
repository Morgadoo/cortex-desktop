Groups 1 to 4 change nothing a person sees. The owner answered the two open questions on 22 December (`docs/reports/DECISOES.md`): without isolation Cortex asks once per chat, and a routine does not publish or change services by itself. One commit per group or caller. Update a test that asserts a changed behaviour in the commit that changes it, naming the requirement; delete none.

Groups 2 to 4 are compiled for tests only until group 5 calls them (design D1). The exceptions are the grant names in Settings → Privacy and the stop in 4.4, which run today and have nothing to act on until a card gives such a grant.

## 1. Record today's answers

- [x] 1.1 Add `turn/engine/policy_tests.rs` (beside the turn harness it drives): a table of calls by surface (chat, code task, Code folder, worker, routine with and without "Allow changes", pausing routine), with today's answer and a counting fake for each destination. Beside it, the one decision's answer for the same call, so every difference is a row to read. `-p` and evaluations are the routine without "Allow changes"; `-p --code` is the code task whose host declines. The animation row runs with `media-extra`; the website row needs an installed browser and says so where there is none.
- [x] 1.2 Add the twenty-step fixture (read, edit, tests, script, `run_code`, background command, named delete, commit) for a code task with bubblewrap, and count its cards and time as the baseline. Skip with a message, not a pass, where bubblewrap cannot run.

## 2. The decision

- [x] 2.1 Add `cortex-kernel/src/approval/decide.rs` with `Facts`, `Verdict`, `Keep` and the rules in the order of D3, not yet called.
- [x] 2.2 Test every combination of the enums for these properties: nobody present never gives Ask; `Outside`, `Protected`, `Unknown` and `Act` never run without the matching `Held`; adding `raised` or removing something from `Held` never loosens the verdict; Plan only reads.

## 3. The facts

- [x] 3.1 Add `turn/tools/facts.rs`. Read commands and paths with `code_auto`'s own reader, as an effect. Add tests that fail when a name in `builtins::NAMES`, the handler table or a built-in connector has no effect.
- [x] 3.2 Classify hand-added servers' tools as `Unknown`, whatever their hints. Decide each note built-in by whether the app can undo it, and record the answer in the table in `design.md`.
- [x] 3.3 Report the real `Place`, including the network setting, and pin isolated calls with `isolated_only`. Test a sandbox that disappears between decision and execution: nothing runs on the host.

## 4. Scope read on every call

- [x] 4.1 Add `scope::current` (folders, agent rules, network, "Allow changes", grants) and look up grants by owner chat. Test that a worker uses its parent's grant and that one under its own name counts for nobody.
- [x] 4.2 Add the `without_isolation`, `site:` and `machine:` grants with plain names in Settings → Privacy, recorded on grant and revoke. Test that an unreadable file grants nothing and that no tool can write one. No card gives them yet: 5.2, 5.4 and 5.5 do.
- [x] 4.3 Add `still_covered`, which decides whether a yes still counts. Test taking back a grant, a folder, an agent rule and "Allow changes" between two decisions, while a card waits, and in a worker. The callers decide again after the card and before dispatch from 5.1 on.
- [x] 4.4 Stop a chat's background commands when its `without_isolation` grant is revoked. Test that another chat's, the person's own and the ones not started under the grant keep running. 5.2 marks a command started under it.

## 5. Move the callers, one commit each

- [x] 5.1 Connectors: `execute_with` and `execute_from_frame` through `tools::admit`. Decide again with `scope::current` after the card and before dispatch, and pass the narrowed scope to the connector. Remove `needs_approval*` and `mode_approves`, and the test-only conditions on `decide`, `facts` and `scope::current`.
- [x] 5.2 Code: `run_code`, `make_animation`, the task's `run`, `terminal_start` and the app's own check of a task (`attempt-check`). Remove `code_gate`, `start_gate` and `automatic_reason`. Test the missing-isolation card in a task and in a Code folder: one card for edits and commands, then `git push` still asks. Mark a background command started under the grant (`Terminals::started_under_grant`). Test that the check never adds a card: allowed, declined before, without a sandbox and in a routine. Test a Code folder that is not a task in Automatic, foreground and background: no command that may do more than read runs without isolation or the chat's yes.
- [x] 5.3 Deletes: run only with the task's isolation and a saved restore point. Test a failed restore point, a wildcard, the worktree's root and a Code folder.
- [x] 5.4 Websites: `browser_act` asks per site, and a web request that is not GET each time. Check the address and Private mode before the card and the host before each step, and record what `browser_view` and `browser_act` show as web content. Test with a local server that counts submissions: zero before the answer and after a redirect to another site.
- [x] 5.5 Machine: input on a networked machine needs the chat's permission. Test an intent that says too little, none, and an accurate one, with and without it.
- [x] 5.6 Other built-ins: `confirm_change`, `delete_todo`, video evidence and the tools with their own card. Remove `change_gate`.
- [x] 5.7 Agent "ask first", Decisor, reviewer and untrusted content feed `raised` on one card. Remove the default model check. Test that an "ask first" card also shows a boundary reason and that no second card follows.
- [x] 5.8 External agents' `permit`, `waits_on_user` and `remote_approval::irreversible` use the same reasons. Test that `Always` from the app, the messenger and the Activity page counts as once when nothing may be kept.

## 6. Nobody there

- [x] 6.1 Derive mode and presence for routines, messengers, evaluations, `-p` and `-p --code`, reading "Allow changes" before each call. Keep sending and acting on websites as "Allow changes" permits today; refuse paying, publishing and unknown effects. Test each with zero contacts at the destination, and that the reason says nobody could approve. A worker of a routine that pauses waits for the routine's card. When a call is refused because nobody was there, the app says in the run's result, in plain words, what was not done and what the person can do.
- [x] 6.2 Keep `--unattended-container` as a value only the CLI can pass. Test that a request from the window and a stored setting cannot set it.
- [x] 6.3 Test the order with R5.10b and R6.11b: after a confidential read or without a receipt, an allowed call is still refused.

## 7. What the person sees

- [x] 7.1 Add the missing-isolation and website cards, the grant names and the advanced setting "When work cannot be isolated". Run `npm run i18n:catalog`, translate into pt (tu), es, fr, de and ar, and run `npm run check:i18n`.
- [x] 7.2 Add journey steps with the stand-in model: twenty steps with zero cards; missing isolation with one card; a push declined with nothing sent; a revoke during a turn. Take before and after images in light and dark.
- [x] 7.3 Ask once more before a command on this computer when the chat read content from outside after the yes (D4a): count the readings per chat in the registry, say why on the card in the six languages, and add the rows to the table. Test each way a command starts in a folder and a task, a worker's reading, the rest of a long result, a reading while the card waits, a restart, "Never ask" and an isolated command.
- [x] 7.4 Say on the card, in everyday words, what the chat has read, and only where it is a reason to ask. Test every kind of source beside another reason and alone.
- [x] 7.5 Ask once more before a step on an allowed website or machine when the chat read from anywhere else after the yes (D4a), and let no yes to a web request that sends be kept. Say why on the card in the six languages, and add the rows to the table. Test the site's own pages, a redirect to another site, another allowed site, a worker's reading, a no, and the first yes.

## 8. Close

- [x] 8.1 Compare the table in 1.1 with the new verdicts. Every difference must match a requirement here. Compare the time of the twenty steps with the baseline. Result: every row that asks or refuses less has its rule in `design.md` under "What changes, by surface". The twenty steps, six runs of each version taken in turn on one busy computer, took 14.2 s (11.2 s of processor) against 17.5 s (11.4 s) before.
- [x] 8.2 Update `docs/architecture.md` and `docs/network.md` (what an allowed site or program can still do). The owner's two decisions are already in `DECISOES.md`. In the plan, add R13.8a2 `automatic-scope-unattended` before R13.8b and make R13.8b depend on it. Record deferred macOS and Windows checks in `track.md`.
- [ ] 8.3 Request a security review of the whole diff by someone who did not write it.
- [x] 8.4 Run `scripts/openspec.sh validate --all --strict` and the checks in CONTRIBUTING.md under "Before you push", including the code and everyday journeys. Result: all pass on Linux. The journeys were `automatic`, `parallel`, `code-offline`, `everyday`, `attempt-check`, `live-runs`, `routine-versions`, `allowed-folders`, `suite-knows`, `suite-hands` and, in a build with `media-extra`, `animation-card`. The `code` journey, which needs a real model and its key, was not run.
