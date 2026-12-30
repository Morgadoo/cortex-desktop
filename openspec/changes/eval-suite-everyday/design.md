## Context

`e2e/user-journeys/run.sh ci` already asserts, on every merge: the first-run welcome and connecting a service; Private refusing a send and waiting (same launch); attachment receipts before sending, and drafts after a rejected send; a task showing on Today; a routine run with "Run now" saying it failed; a chat document listed in the Library, widgets, run code and pages; report versions of routine runs; Today to a run's file by keyboard; the project page and the Library's project scope; unsent messages and unfinished replies across a restart, and temporary chats leaving nothing; costs stopping a code task; code tasks, checks and approvals being granted. The suite does not repeat these.

## Where it lives (layers)

Test code only, in `e2e/user-journeys/`: `suite.sh` (runner), `suite.py` (case bookkeeping, evidence, report) and one file per part. `run.sh` keeps owning the profile, the secrets service, the test model and the driver. No app layer changes. `mock_model.py` additionally records the text each request sent, so a case can tell what reached the model.

`chat/automation/evals.rs` is not extended: its `Case` grades a model's answer to one prompt, unattended and read-only, while these cases need clicks, restarts and files. The roadmap's "check by saved state" is met by the suite.

Running commands, files and approvals: every case works in a throwaway home folder on a virtual display and a session bus of its own, as the journeys do. The only command a case lets the model ask for is declined.

## The nineteen cases

"Sent" means what the test model received. The parts are balanced so that they end together.

Part `suite-return` (closes Cortex and opens it again on the same profile, twice):

| Case | State read | Regression it catches |
|---|---|---|
| `private-after-restart` | the Private setting, the chat file, sent | Private is silently off after reopening, or a message leaves anyway |
| `attachment-after-restart` | the chat file, sent | a follow-up after reopening no longer carries the attached file |
| `reminder-missed` | the project's task list | a reminder that came due while Cortex was closed is lost |
| `routine-missed-fails` | the routines file, the failed run's chat | a routine due while closed never runs, or fails without keeping why, or takes the other with it |
| `trash-and-back` | the chat file, the trash | a deleted chat cannot be brought back whole |
| `app-keeps-progress` | what the app made in the chat reads back from its storage | the progress in an app is gone after closing Cortex. The `app-storage` journey also covers reopening; here it is part of the ordinary day, on the packaged build too |
| `mode-kept` | the mode on the pill in Chat and in Code, and in Settings | a new profile is not in Automatic, a saved choice is lost, or one pillar changes the other (`automatic-default`) |

Part `suite-knows`:

| Case | State read | Regression it catches |
|---|---|---|
| `memory-used-and-forgotten` | the memory file, sent | a saved fact stops reaching new chats, or a deleted one keeps reaching them |
| `project-stays-inside` | sent | a project's instructions or facts reach a chat outside it, or stop reaching its own |
| `decision-from-another-chat` | the decision log, sent | a decision no longer keeps its source chat or no longer reaches the project's next chat |
| `library-source` | the chat file | an answer about a library document keeps no record of which document it came from |
| `cost-saved` | the chat file, the month's usage | the cost of a chat stays at zero or is not counted in the month |
| `result-origin` | the saved document, the chat file | a document no longer says which chat and model made it |
| `vault-note` | the Markdown file in a test vault | what is typed in Notes is not in the file, or overwrites a change made outside Cortex |

Part `suite-hands`:

| Case | State read | Regression it catches |
|---|---|---|
| `keyboard-task` | the person's task list | a task cannot be added and completed without a mouse |
| `keyboard-decline` | the focus, the mode, the file the command would write, the chat file | Decline takes more than one Shift+Tab from the message box, or declining runs the command anyway |
| `edit-keeps-earlier` | the chat file, sent | editing a message destroys the earlier answer, or sends the old text too |
| `automatic-no-card` | the cards shown, the files in the task's folder | twenty reversible steps in a new task stop to ask (`automatic-default`). Not checked where bubblewrap cannot run; the run says so |
| `automatic-push-declined` | the branches of the remote, the cards shown | publishing goes ahead without asking, or after Decline (`automatic-default`) |

The vault case goes through the system's folder dialog, typed into with `xdotool`: the dialog opens on the run's throwaway home, and the vault is created there.

The runner takes the binary from `CORTEX_APP`, as `run.sh` does, so the same set runs on a release build. No case depends on a debug-only behaviour: the profile carries the data-format manifest a release build requires.


## Report

Each case writes `<OUT>/report/<case>/report.json` with exactly the fields of the headless run's report (R13.1a, `chat/cli/headless_code.rs`); a unit test compares the two lists. `ending` is `done` or `unverified`, `exit_code` 0 or 4, `message` says what was expected, what was found and where the evidence is, `model` is the test model, `seconds` the case's time. Evidence (copies of the saved state read and, on failure, a screenshot) is beside it; the app's log of each launch is in the part's `logs/`. The terminal shows one `pass` or `FAIL` line per case, as the journeys do.

## Time

The three parts run side by side. Target: about a minute on the CI runner after the build, which the job already did. Measured on a developer computer: 49 s for the whole set at a load of about 20, 69 s at a load of about 40.

## Sample with a real local model

The sixteen cases read what the test model received and ask for its `[mock:...]` behaviours, so eleven of them have a version for a real model (`suite_real.py`), run three times each:

```sh
CORTEX_REAL_URL=http://127.0.0.1:8080 CORTEX_REAL_MODEL=<catalogue id> e2e/user-journeys/suite.sh --real
```

Run on 30/12/2026 with Qwen3.5 4B: 29 of 33 passed. Of the four failures, one was a bug of the app, one a gap in the case, one the model's arithmetic and one its choice of tool. The results are in `docs/ensaio-modelo-local.md`. The times were not kept, because other work ran on the computer. CI does not run this sample.

## Proof that each case can fail

On 23/12/2026 the app was built with a temporary, uncommitted switch that broke one guarded behaviour per case, and the whole suite was run against it: 0 of 15 passed. The switch was then removed, the app rebuilt and the suite run again. The sixteenth case and the Shift+Tab path were added later and proved the same way. A case that fails closes the dialogs it left open, so the next one fails only for its own reason.

| Case | What was broken | What the failure said |
|---|---|---|
| `private-after-restart` | Private is turned off at start-up | expected Private still on after reopening; found `"private": false` |
| `attachment-after-restart` | attachments are dropped from saved chats at start-up | expected the follow-up to carry the attached file; found a request without it |
| `reminder-missed` | a reminder already overdue is skipped | expected the missed reminder to be recorded as shown; not after 25 s |
| `routine-missed-fails` | a late routine does not run | expected both overdue routines to run by themselves; not after 30 s |
| `trash-and-back` | Restore does nothing | expected the chat's file back; not after 10 s |
| `memory-used-and-forgotten` | deleting a fact does nothing | expected the deleted fact gone from the memory file; found it there |
| `project-stays-inside` | a project fact applies everywhere | expected nothing of the project in an outside chat's requests; found it |
| `decision-from-another-chat` | a decision is saved without its source | expected the decision to keep its chat; found `"source": null` |
| `library-source` | a passage carries no document name | expected the passage and the document's name in the chat; name missing |
| `cost-saved` | usage adds no cost | expected USD 0.0300; found `"cost": 0.0` |
| `result-origin` | the assistant's document is saved as the person's | expected the first version to be the assistant's; found `"author": "user"` |
| `vault-note` | saving a note writes nothing | expected what was typed in the file; not after 10 s |
| `keyboard-task` | the task's checkbox is out of the Tab order | expected Tab to reach it; not after 60 times |
| `app-keeps-progress` | saving an app's storage writes nothing | expected the app to show count 2; not after 20 s |
| `keyboard-decline` | Shift+Tab does not go to the card | expected one Shift+Tab to reach Decline; found the message box |
| `keyboard-decline` | Decline approves | expected no `ready.txt`; the command ran |
| `edit-keeps-earlier` | an edit keeps no other version | expected the earlier message and answer kept; found `[]` |
