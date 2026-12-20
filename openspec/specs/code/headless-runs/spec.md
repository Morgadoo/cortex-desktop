# code/headless-runs Specification

## Purpose

Run isolated Code tasks from the command line with explicit limits and machine-readable outcomes.

## Requirements

### Requirement: A code task runs from the command line
`cortex-desktop -p --code <dir>` with a prompt (`--task-file`, an argument or standard input) SHALL run one code-task turn with no window, on the same turn loop and code tools as a code task in the app, in Automático, with nobody to answer an approval.

#### Scenario: A small fix
- **WHEN** `cortex-desktop -p --code repo --task-file fix.md` runs and the model edits a file and runs the tests
- **THEN** the run prints the model's summary and exits 0

### Requirement: A headless code run has limits and exit codes
A headless code run SHALL honour `--model`, `--max-turns`, `--max-tokens`, `--max-price` and `--time-limit`, and exit 0 when the turn ended, 1 on a usage or settings error, 2 when the model failed, 3 when a limit stopped it.

#### Scenario: The time limit
- **WHEN** the run reaches `--time-limit`
- **THEN** the turn stops and the run exits 3 with the reason

### Requirement: On this computer a code run touches nothing of the user's
Without `--unattended-container`, the run SHALL work in a temporary git worktree of the folder's repository, with the app's data in a temporary folder holding only a copy of the provider settings. Both SHALL be removed at the end unless `--keep` keeps the worktree. A folder outside a git repository SHALL be refused.

#### Scenario: The checkout is untouched
- **WHEN** the run edits files and ends
- **THEN** the changes are reported in the report's diff and the original checkout has none of them

### Requirement: On this computer nothing outside the sandbox runs
Without `--unattended-container`, the run's commands SHALL run in the code task's sandbox, and a call that would ask the user SHALL be refused.

#### Scenario: A command outside the sandbox
- **WHEN** the model asks for a command that would run on the computer, outside the task's sandbox
- **THEN** the call is refused and the turn goes on without it

### Requirement: Approving everything only inside a container
`--unattended-container` SHALL make the run work in the folder itself, give its file tools the whole file system except the run's own data folder, and answer every approval yes, including the untrusted-content check. The flag SHALL be refused, with exit code 1 and nothing run, unless `/.dockerenv` or `/run/.containerenv` exists. The desktop app's approvals SHALL NOT change.

#### Scenario: The flag outside a container
- **WHEN** `--unattended-container` is given on a computer with neither marker
- **THEN** the run stops before calling the model and says the flag only runs inside a container

### Requirement: A code run writes a report
With `--output-dir`, the run SHALL write `report.json` with: the model, the folder, where it ran, how it ended and why, the final message, model calls, tool calls with each step's tool, input, result and error flag, the number of failed calls, the stuck guard's nudges and whether it would have stopped the turn, input, output and cached tokens, the provider's cost, the cost at `--prices in,cached,out` (US dollars per million tokens) when given, the time, and on this computer the worktree's diff.

#### Scenario: A model the catalog does not price
- **WHEN** the run uses a model with no catalog price and `--prices 0.15,0.03,0.50`
- **THEN** the report's `priced_cost` is the tokens at those prices, with cached input at the cached price

### Requirement: A run nobody watches checks its work before it ends
In a headless code run, the first model reply that claims the work is done SHALL be answered once with a check, saved in the conversation: the task's text again, what to hold against it, and the files that are changed or new and not committed. The run SHALL end at the model's next reply that is a summary of the work. The desktop app's turns SHALL NOT get this check, and `--without done-check` SHALL leave it out.

#### Scenario: A claim that the work is done
- **WHEN** the model of a headless run replies with a summary of finished work after its tool calls
- **THEN** the conversation gains one check with the task's text, the model gets another step, and its next summary ends the run

#### Scenario: What the check holds
- **WHEN** the check is made in a git repository with two changed files
- **THEN** it asks for names, paths and formats as the task writes them, every listed part, a run or test since the last change, and what must be left running or committed, and it lists the two files

#### Scenario: A very long task
- **WHEN** the task's text is longer than 8,000 characters
- **THEN** the check points at the conversation's first message instead of repeating it

#### Scenario: The check is made once
- **WHEN** the model answers the check and later replies again without a tool call
- **THEN** no second check is added

### Requirement: A brief last reply is asked about, not taken as the end
In a headless code run, a reply with no tool call of under 200 characters in one paragraph SHALL be answered with a note asking for the next tool call or the summary of the work, within the turn's limit of notes, and SHALL NOT spend the check.

#### Scenario: A line that is not a summary
- **WHEN** the model replies "Let me look at the main loop once more." with no tool call
- **THEN** it is asked for the tool call or the summary, the check is not spent, and the run goes on

### Requirement: A run nobody watches is told so
A headless code run's prompt SHALL say that nobody will answer or read its messages until it ends, that what counts is what is left on disk and running against the task's exact wording, and, inside a disposable container, that a process to be left running is started with `terminal_start`.

#### Scenario: The prompt of a container run
- **WHEN** a headless run starts with `--unattended-container`
- **THEN** its prompt says nobody is watching, what counts at the end, and how to leave a process running

### Requirement: A run nobody watches waits out a provider's failure
In a headless code run, a model call that fails in a way that may pass SHALL be tried up to twelve times, waiting 2, 4, 8, 16, 32 and then 60 seconds between them, and every provider failure SHALL count as one that may pass except a refusal and an answer with a 4xx status. A turn in the app SHALL keep its three tries and its own reading of what may pass.

#### Scenario: The provider is down for a minute
- **WHEN** the model endpoint refuses connections for one minute during a headless run
- **THEN** the run goes on when it answers again, without ending with a model error

#### Scenario: The provider answers that the model is not available
- **WHEN** the provider answers a call of a headless run with an error it does not mark as passing, such as "Model is not available"
- **THEN** the call is tried again, and the run does not end with a model error

#### Scenario: A request the provider will never take
- **WHEN** the provider answers 400 to a call of a headless run
- **THEN** the run ends with the error, without trying again

### Requirement: A container run's background commands outlive it
With `--unattended-container`, a command started with `terminal_start` SHALL write its output to a file the app follows, not to a pipe the app holds, and SHALL NOT be stopped when the run ends. `terminal_read` and `terminal_stop` SHALL work on it as on any other. Outside such a run, background commands SHALL be started and stopped as before.

#### Scenario: A web server left running
- **WHEN** the model starts a server that logs every request with `terminal_start` and the run ends
- **THEN** the server still answers requests afterwards

### Requirement: No safety side-call where every answer is yes
With `--unattended-container`, a tool call SHALL NOT be sent to the model for the Automático safety check, since the run answers every approval yes. Without the flag, and in the desktop app, the check SHALL run as before.

#### Scenario: A command in a container run
- **WHEN** the model runs a shell command in a container run
- **THEN** one model call is made for the step, and none for a safety check

### Requirement: A coding turn is told when its changes pile up untested
In a coding session whose project has a usual test command, the app SHALL count the file changes made since a command last ran tests, and after every six changes without a test run SHALL tell the model so in a note with the test command, not saved in the conversation. A known test runner, or a script whose name says test, SHALL count as a test run; installing a runner SHALL NOT. `--without test-gate` SHALL leave the count out.

#### Scenario: Six edits and no test
- **WHEN** the model changes files six times in a Go project without running a test
- **THEN** its next request says that six file changes have had no test run and names `go test ./...`

#### Scenario: A test run clears the count
- **WHEN** the model runs `python -m pytest tests/test_x.py` after five changes
- **THEN** no note is added until six more changes are made without a test run

### Requirement: A run nobody watches does not end on untested changes unsaid
In a headless code run, the check before the end SHALL say where the tests stand when files changed after the last test run. When the summary still comes with changes no test has seen, the run SHALL go on once with a note asking for the tests to be run or for the reason they cannot run; the next summary SHALL end the run.

#### Scenario: The summary comes before the tests
- **WHEN** the model of a headless run gives its summary with three file changes made after its last test run
- **THEN** it is asked once to run the tests, and its next summary ends the run whether or not it ran them

### Requirement: The task is read against the diff before a run nobody watches ends
When the model of a headless code run started with `--review` in a git repository gives its first summary, the app SHALL make one model call that sees only the task and the changes made since the run began, asking what the task asks for that the changes do not do. The call SHALL be streamed, so that a long silence before its answer does not lose it. Findings SHALL be added to the check the model gets. A run without `--review` SHALL NOT make the call, and neither SHALL the desktop app's turns.

#### Scenario: A run that did not ask for it
- **WHEN** a headless run without `--review` gives its first summary
- **THEN** it gets the check alone, and no further model call is made

#### Scenario: What the reviewing call sees
- **WHEN** the call is made after 150 steps of work
- **THEN** it carries the task, the diff against the commit the run started on cut at 80,000 characters, and the new files, and nothing of the conversation

#### Scenario: A part of the task is missing from the changes
- **WHEN** the task lists four behaviours and the diff implements three
- **THEN** the check the model gets names the fourth, and the run goes on

#### Scenario: Nothing is missing
- **WHEN** the reviewing call answers that nothing is missing
- **THEN** the check is given as it is without the review

### Requirement: The check asks for one real use from start to end
The check before a headless run ends SHALL ask the model to use what it built once from start to end, the way the task will use it, and to compare what comes out with what the task asks for.

#### Scenario: A server that is up but answers wrongly
- **WHEN** the task asks for a service that others will call and the model has only seen it start
- **THEN** the check asks for one call made as the task's user would make it, and its result held against the task

### Requirement: A run with a time limit is told when little of it is left
A headless code run started with `--time-limit` SHALL say nothing of the limit while less than three quarters of it have passed. When three quarters and when 88 % have passed, the model's next request SHALL carry a note, not saved in the conversation, with the minutes left of the run's time and what they ask of it; each SHALL be said once. A turn in the app SHALL get no such note.

#### Scenario: Time is plenty
- **WHEN** a run with a limit of 90 minutes ends its work after 15
- **THEN** no request of the run mentioned the limit

#### Scenario: Three quarters of the time are used
- **WHEN** a run with a limit of 30 minutes finishes a step 23 minutes in
- **THEN** its next request says that about 7 of the run's 30 minutes are left and asks for a state that counts as it is

#### Scenario: A step that takes a quarter of the time
- **WHEN** one step takes the run from 60 % to 90 % of its time
- **THEN** only the note for the end is added, asking to finish now

### Requirement: A run near its time limit ends with its answer
A headless code run with a time limit SHALL skip the reading of the task against the diff once three quarters of the time have passed, SHALL take a reply with no tool call as the answer without a further check once 88 % have passed, and at 94 % SHALL take the model's next step for its last, with no tools. The limit itself SHALL still stop the run.

#### Scenario: The summary comes with two minutes left of thirty
- **WHEN** the model gives its first summary 28 minutes into a run of 30
- **THEN** the run ends with that summary, with no check and no review

#### Scenario: The model is still working at 94 %
- **WHEN** the model would make another tool call 29 minutes into a run of 30
- **THEN** it is asked to answer now from what it has done, and the run ends with that answer
