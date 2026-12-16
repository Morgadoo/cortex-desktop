# Spec Delta

## MODIFIED Requirements

### Requirement: Notebook and Decisions promise nothing
Until it has content, the Decisions tab SHALL say that the project has no decisions yet and how one is recorded, and otherwise SHALL show the project's decision log as capability `projects/decision-log` defines it. The Notebook tab SHALL show the project's notebook as capability `projects/project-notebook` defines it.

#### Scenario: The Notebook before it exists
- **WHEN** the user opens the Notebook tab of a project with no notebook
- **THEN** it says Cortex writes the notebook from the project's chats and offers to write it or update it now

#### Scenario: Decisions before they exist
- **WHEN** the user opens the Decisions tab of a project with no decision
- **THEN** it says no decisions are recorded and how to record one, and offers a field to type one
