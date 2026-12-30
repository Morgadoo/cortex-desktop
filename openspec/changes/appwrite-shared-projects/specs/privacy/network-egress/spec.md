# Spec Delta

## ADDED Requirements

### Requirement: Privado pauses shared projects
With Privado on, the app SHALL NOT contact the Appwrite of a shared project unless it is on this computer. Turning Privado off SHALL NOT send anything: sharing SHALL stay paused until the person resumes it, after seeing what will go.

#### Scenario: Turning Privado on
- **WHEN** a project is shared and the person turns Privado on
- **THEN** the live connection closes, changes wait on this computer, and the project page says that Private is the reason

#### Scenario: Turning Privado off
- **WHEN** the person edits a shared note with Privado on and then turns Privado off
- **THEN** nothing is sent until they choose Resume, which lists that note
