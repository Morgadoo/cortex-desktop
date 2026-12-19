## ADDED Requirements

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
