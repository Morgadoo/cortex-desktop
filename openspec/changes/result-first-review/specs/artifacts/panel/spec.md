## MODIFIED Requirements

### Requirement: The model's changes open for review
When the model changes an existing artifact during the turn being shown live, the panel SHALL open that artifact for review, with "Accept" and "Undo". A document or a code file SHALL open on its changes, comparing the version before the change with the version the change saved; every other type SHALL open on the result. Re-drawing an earlier conversation SHALL NOT open a review.

#### Scenario: A targeted edit during a turn
- **WHEN** the model edits one sentence of a document during the live turn
- **THEN** the panel opens on that document showing the added and removed lines and the buttons Accept and Undo

#### Scenario: A change to an app during a turn
- **WHEN** the model changes an app during the live turn
- **THEN** the panel opens on the changed app itself, with the buttons Show changes, Undo and Accept

#### Scenario: Reopening the chat later
- **WHEN** the person opens a chat whose earlier turn edited a document
- **THEN** the panel does not open by itself

## ADDED Requirements

### Requirement: A review goes between the result and its changes
"Show changes" in a review SHALL switch between the result and the added and removed lines without saving anything. The review of an image, which has no lines, SHALL NOT offer it.

#### Scenario: Looking at an app's changes
- **WHEN** the person chooses Show changes in the review of an app and then chooses it again
- **THEN** the panel shows the added and removed lines, and then the app, and the artifact has the same versions as before
