## ADDED Requirements

### Requirement: Discover installed ACP agents
Cortex SHALL recognise Claude Agent, Gemini CLI, Codex, goose, OpenCode, Qwen Code and Mistral Vibe on PATH and preserve custom overrides.

#### Scenario: OpenCode is installed
- **WHEN** a task selects OpenCode (ACP)
- **THEN** the client launches `opencode acp` in the task folder

### Requirement: Sign in on demand
When authentication is required the client SHALL offer advertised methods, authenticate with the selected ID and retry the interrupted request once.

#### Scenario: Sign in during resume
- **WHEN** session load requires authentication and the user selects a method
- **THEN** authentication succeeds before the same session is loaded again

### Requirement: Show agent progress
The task SHALL display plan entries with status and file diffs from tool calls and updates.

#### Scenario: The agent edits a file
- **WHEN** a plan and a diff arrive before the answer
- **THEN** the task shows the steps, path, removals and additions alongside the answer

### Requirement: Respect ACP permission scope
The client SHALL remember Always for the same action, agent and conversation until revoked and SHALL leave Once and Deny transient.

#### Scenario: A new process repeats a request
- **WHEN** the person previously chose Always and a later turn requests the same action
- **THEN** Cortex selects the offered allow option without another card
