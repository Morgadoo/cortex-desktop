# project-agent-setup Specification

## Purpose

Let people organise chats and agents in projects without losing edits or granting unintended access.

## Requirements

### Requirement: Create while assigning
The assignment picker SHALL support creating a named project with Enter or a visible action, including the first project.

#### Scenario: New name
- **WHEN** a person submits a new name
- **THEN** the project is created and sharing confirmation precedes moving the chat

### Requirement: Project agents
People SHALL be able to create an agent in a project and associate existing agents with multiple projects.

#### Scenario: Shared agent
- **WHEN** an agent joins a second project
- **THEN** both projects list it without changing permissions

### Requirement: Safe agent editing
Setup SHALL preserve current input, offer tools based on purpose and allow returning from Advanced.

#### Scenario: Research draft
- **WHEN** someone describes web research and opens Advanced
- **THEN** web search is suggested and returning keeps the wizard draft

### Requirement: Consistent disclosures
Expandable sections SHALL indicate state consistently and support keyboard activation in both themes.

#### Scenario: Activity
- **WHEN** someone toggles Activity twice
- **THEN** the indicator and content return to their initial state
