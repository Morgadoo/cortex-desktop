# agents/run-artifacts Specification

## Purpose

Keeps each agent run's report and the results the person asks for as versioned artifacts in the store, linked from the agent page.

## Requirements

### Requirement: Each run of an agent leaves a report in the store
When a task that runs as an agent ends, however it was started, the app SHALL write a Documento of subtype `run-report` to the artifact store that says what the run was asked, the tools it used with their counts, whether it finished, and its answer. Its `provenance.origin.agentRun` SHALL name the agent, the run, the task, the trigger and the start and end times. A task without an agent SHALL leave no report.

#### Scenario: A manual run appears in the gallery with its origin
- **WHEN** the person presses Run now on a task of the agent "Notícias" and the run ends
- **THEN** the store holds a `run-report` document titled with the task's title whose `origin.agentRun` has the agent's id and name, a run id, the task's id, the trigger `manual` and the start and end times
- **AND** the gallery lists it with the line "From a run of the agent Notícias"

#### Scenario: A run that did not finish still reports
- **WHEN** a scheduled run of an agent ends without an answer
- **THEN** its report says it did not finish, with the trigger `schedule`

#### Scenario: A task without an agent
- **WHEN** a scheduled task with no agent ends
- **THEN** no report is written

### Requirement: The report speaks the interface's language
A run's report SHALL write its fixed labels (the agent, what started it, the times, the status and the section headings) in the language the app's window was last shown in, even when no window is open, as for a scheduled run; English when that language has no translation for them.

#### Scenario: A scheduled run with a Portuguese interface
- **WHEN** the interface is in Portuguese and a task's schedule runs its agent
- **THEN** the report's headings read "O que lhe foi pedido", "Ferramentas que usou" and "Resultado"

### Requirement: A report keeps little
A run's report SHALL NOT keep tool inputs or outputs, and SHALL cut the prompt and the answer to a bounded length.

#### Scenario: A long answer
- **WHEN** a run's answer is longer than the bound
- **THEN** the report holds the start of it, and no tool's input or output

### Requirement: A rerun adds a version
A later run of the same task by the same agent SHALL add a version to that task's report (and to each kept file of the same name) instead of a new artifact, with a version message that names the run, its trigger and its times; identical content SHALL add no version.

#### Scenario: Two runs, one report
- **WHEN** the same task of the same agent runs twice with different answers
- **THEN** the store has one report for it, with two versions

#### Scenario: Another task makes its own report
- **WHEN** the same agent runs a second task
- **THEN** that task gets a report of its own

### Requirement: Produced files are kept only when the person asks
By default a run SHALL keep only its report. When the agent's advanced option "Keep the files its runs write" is on, the text files the run wrote with the file tools SHALL also be kept as artifacts with the same `origin.agentRun`, at most 10 per run and 1 MiB each, versioned by file name across runs.

#### Scenario: Off by default
- **WHEN** a run of an agent without the option writes `notes.md`
- **THEN** only the report is written

#### Scenario: On
- **WHEN** the option is on and the run writes `notes.md`
- **THEN** a Documento titled `notes.md` with the run's origin is written too

### Requirement: Run results take the agent's or the person's classification
A run's artifacts SHALL take the agent's "Classification of its results" when set, else the person's default for new artifacts; when the run's chat read confidential content, a class that a cloud model could read SHALL become `confidential`. The R5.10 gate SHALL then decide which models read them.

#### Scenario: The person's default
- **WHEN** the agent has no classification of its own and the person's default is `internal`
- **THEN** its run's report is `internal`

#### Scenario: The agent's own
- **WHEN** the agent's results are set to `confidential`
- **THEN** its run's report is `confidential` and a cloud model is not given it

### Requirement: The agent page leads to its runs' artifacts
The agent page SHALL have a "Results" action that opens the gallery filtered to that agent's runs.

#### Scenario: From the agent to its results
- **WHEN** the person presses Results on the page of the agent "Notícias"
- **THEN** Biblioteca → Artefactos opens with the Origin filter on that agent and shows its reports

### Requirement: Routine results explain missing evidence
The routine history and agent report SHALL identify why a turn was unverified.

#### Scenario: Text imitates a call
- **WHEN** a routine ends with only a textual tool call
- **THEN** its result explains that the call was written as text and does not report success
