## ADDED Requirements

### Requirement: The origin names the agent run
`provenance.origin` SHALL describe an agent run as one optional object, `agentRun`, with the agent's `agentId` and `agentName`, the run's `runId`, the optional `taskId`, the `trigger` (one of `schedule`, `manual`, `folder`, `feed`, `api`) and the run's `startedAt` and `endedAt`; the schema and the Rust types SHALL accept the same objects and refuse a field neither defines.

#### Scenario: A run's origin is valid on both sides
- **WHEN** a manifest's origin holds an `agentRun` with every required field
- **THEN** both the JSON Schema and the Rust types accept it and a round trip keeps it unchanged

#### Scenario: An unknown trigger is refused
- **WHEN** `agentRun.trigger` is `cron`
- **THEN** both sides refuse the manifest
