## Context

`e2e/user-journeys/run.sh ci` already asserts, on every merge: the first-run welcome and connecting a service; Private refusing a send and waiting (same launch); attachment receipts before sending, and drafts after a rejected send; a task showing on Today; a routine run with "Run now" saying it failed; a chat document listed in the Library, widgets, run code and pages; report versions of routine runs; Today to a run's file by keyboard; the project page and the Library's project scope; unsent messages and unfinished replies across a restart, and temporary chats leaving nothing; costs stopping a code task; code tasks, checks and approvals being granted. The suite does not repeat these.

## Where it lives (layers)

Test code only, in `e2e/user-journeys/`: `suite.sh` (runner), `suite.py` (case bookkeeping, evidence, report) and one file per part. `run.sh` keeps owning the profile, the secrets service, the test model and the driver. No app layer changes. `mock_model.py` additionally records the text each request sent, so a case can tell what reached the model.

`chat/automation/evals.rs` is not extended: its `Case` grades a model's answer to one prompt, unattended and read-only, while these cases need clicks, restarts and files. The roadmap's "check by saved state" is met by the suite.

Running commands, files and approvals: every case works in a throwaway home folder on a virtual display and a session bus of its own, as the journeys do. The only command a case lets the model ask for is declined.

## The fifteen cases

"Sent" means what the test model received. The parts are balanced so that they end together.

Part `suite-return` (closes Cortex and opens it again on the same profile, twice):

| Case | State read | Regression it catches |
|---|---|---|
| `private-after-restart` | the Private setting, the chat file, sent | Private is silently off after reopening, or a message leaves anyway |
| `attachment-after-restart` | the chat file, sent | a follow-up after reopening no longer carries the attached file |
| `reminder-missed` | the project's task list | a reminder that came due while Cortex was closed is lost |
| `routine-missed-fails` | the routines file, the failed run's chat | a routine due while closed never runs, or fails without keeping why, or takes the other with it |
| `trash-and-back` | the chat file, the trash | a deleted chat cannot be brought back whole |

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
| `keyboard-decline` | the file the command would write, the chat file | declining an approval runs the command anyway |
| `edit-keeps-earlier` | the chat file, sent | editing a message destroys the earlier answer, or sends the old text too |

Two places are kept free, outside the fifteen:

- the cases about the Automatic mode, added once R13.8b is merged;
- "an app made in a chat keeps its progress after a restart", added once the change that gives such apps their own storage is merged.

The vault case goes through the system's folder dialog, typed into with `xdotool`: the dialog opens on the run's throwaway home, and the vault is created there.

The runner takes the binary from `CORTEX_APP`, as `run.sh` does, so the same set runs on a release build. No case depends on a debug-only behaviour: the profile carries the data-format manifest a release build requires.


## Report

Each case writes `<OUT>/report/<case>/report.json` with exactly the fields of the headless run's report (R13.1a, `chat/cli/headless_code.rs`); a unit test compares the two lists. `ending` is `done` or `unverified`, `exit_code` 0 or 4, `message` says what was expected, what was found and where the evidence is, `model` is the test model, `seconds` the case's time. Evidence (copies of the saved state read and, on failure, a screenshot) is beside it; the app's log of each launch is in the part's `logs/`. The terminal shows one `pass` or `FAIL` line per case, as the journeys do.

## Time

The three parts run side by side. Target: about a minute on the CI runner after the build, which the job already did.

## Proof that each case can fail

Each case is shown to go red by breaking what it guards, locally and temporarily.

| Case | What was broken | What the failure said |
|---|---|---|
| (filled in as the cases are built) | | |
