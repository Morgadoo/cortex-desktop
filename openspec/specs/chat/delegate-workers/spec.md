# chat/delegate-workers Specification

## Purpose

Give each delegated worker a valid conversation so its turn and result can be saved.

## Requirements

### Requirement: A delegate worker runs in a conversation the store accepts
Each worker the `delegate` tool starts SHALL run in a temporary conversation whose id is a valid conversation id, whatever the id of the chat that started it, and that conversation SHALL be deleted when the worker reports. An artifact a worker makes SHALL belong to the chat that started it.

#### Scenario: A worker of a chat made by the window
- **WHEN** a chat whose id is a uuid delegates a task
- **THEN** the worker reaches its model and returns its report, and no worker conversation is left saved

#### Scenario: A worker makes an artifact
- **WHEN** a worker's turn creates an artifact
- **THEN** the artifact's origin names the chat that started the worker
