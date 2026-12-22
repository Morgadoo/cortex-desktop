# Spec Delta

## ADDED Requirements

### Requirement: Each invocation keeps its own starting details
Each saved routine result SHALL identify the invocation, task, agent and conversation and retain that invocation's starting model, effort and execution place. It SHALL NOT infer those facts from the chat's first turn, later replies, current settings or a temporary activity record.

#### Scenario: An agent follows up in the same conversation
- **WHEN** a routine runs twice in one conversation with different models, effort and execution places, then the agent changes and recent activity expires
- **THEN** after restart each invocation still reports its own starting values and run identifier
- **AND** the conversation's original starting details are unchanged

### Requirement: Historical outputs refer to exact versions
Given a recorded invocation, the local result lookup SHALL return only its saved outputs with artifact ID, version ID and report or file role. The report SHALL be identified by the `run-report` subtype, not document type, date or title. Missing or ambiguous evidence SHALL yield an explicit unavailable result, never a different version.

#### Scenario: Five outputs and a later edit
- **WHEN** a run leaves a report and four files and a later run or manual edit changes their heads
- **THEN** the first run still resolves its five original versions and only the report is identified as such
- **AND** equally titled documents and other tasks' outputs are excluded

#### Scenario: No trustworthy binding
- **WHEN** an old report has only a creation origin, or the requested output has been deleted
- **THEN** lookup does not infer a version from chat ID, display name, message, timestamp or current head and reports missing evidence

### Requirement: Reruns maintain result privacy
An automatic save SHALL preserve the stricter of the existing artifact classification and the incoming run classification. A private result SHALL NOT expose its content or execution details through a public activity index.

#### Scenario: An internal result is rerun with confidential inputs
- **WHEN** a routine that once saved an internal report now reads confidential information
- **THEN** its new result is protected before it becomes readable and the remote model gate denies access
- **AND** a later ordinary rerun cannot automatically lower the classification

### Requirement: A kept file needs evidence of a write
Only an opted-in file with a successful matching write or edit result from that invocation SHALL be eligible for collection. A requested path alone SHALL NOT authorize a read.

#### Scenario: An attempted edit is refused
- **WHEN** a file already exists but the agent's edit was refused, failed or never returned a result
- **THEN** the routine does not read or attribute that file on the strength of the request
