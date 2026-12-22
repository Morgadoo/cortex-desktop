## ADDED Requirements

### Requirement: The evaluator judges with its own test and command
The runner SHALL judge a candidate with the test files and command pinned in the case, applied over the pinned parent commit, and SHALL NOT take either from the candidate.

#### Scenario: The candidate rewrites the evaluator's test
- **WHEN** a candidate changes a test file the case names, or a file that decides how tests run
- **THEN** the judged tree holds the evaluator's version and the attempt records the path as protected

### Requirement: The test command runs isolated
`--test` SHALL run the command with no network, no access to the home folder, a read-only tree and a time limit, and SHALL end every process it started. Without a usable sandbox it SHALL NOT run the command.

#### Scenario: A candidate reaches outside
- **WHEN** code under test opens a network connection or writes to the judged tree
- **THEN** the operation fails inside the sandbox

#### Scenario: A test never ends
- **WHEN** the command passes its time limit or leaves a child process running
- **THEN** the runner ends the whole process tree and records the outcome

### Requirement: Cases are pinned and proved
The repository SHALL hold fifteen historical cases with full parent and fix commit ids, and `--prove` SHALL report for each whether the test fails on the parent and passes with the historical fix.

#### Scenario: A case stops proving itself
- **WHEN** the parent passes or the fix fails
- **THEN** `--prove` names the case and exits with a failure

### Requirement: Every round is recorded or named as missing
The runner SHALL record per attempt the diff, the agent's and the test's exit codes, tokens, cost, time and failures, for two repetitions of each model named on the command line unless told otherwise. The report SHALL list every missing or unusable round.

#### Scenario: A provider fails during a run
- **WHEN** the agent ends because of the model or the network
- **THEN** the round is reported as unusable and not counted as a pass or a fail

#### Scenario: A run is interrupted
- **WHEN** the report is made before all rounds ran
- **THEN** each missing case, model and repetition is listed and the report exits with a failure
