# Spec Delta

## ADDED Requirements

### Requirement: A project chat's header shows what it uses in both modes
In both simple and advanced mode, the header of a chat in a project SHALL show what the chat uses from the project ("Using: …"), as capability `projects/project-notebook` defines it.

#### Scenario: A project chat in simple mode
- **WHEN** advanced options are off and a chat of a project with instructions is open
- **THEN** the header shows "Using:" with the instructions

#### Scenario: A chat outside any project
- **WHEN** a chat in no project is open
- **THEN** the header shows no "Using:" line
