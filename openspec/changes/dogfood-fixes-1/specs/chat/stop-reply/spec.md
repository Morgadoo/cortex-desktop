## ADDED Requirements

### Requirement: A turn stuck on the same failing call stops
When the model makes the same tool call with the same arguments and it fails the same way three times in a row, the third result SHALL tell the model to change approach. At the fifth, the turn SHALL end after that step, and the assistant SHALL tell the user, in their language, that it stopped because it was repeating a failing step and ask what to do differently. A success in between SHALL reset the count.

#### Scenario: An edit that keeps failing
- **WHEN** the model repeats the same failing file edit
- **THEN** after the fifth attempt the turn ends with the message, and no sixth attempt runs

### Requirement: A failed edit is never shown as done
A file edit or write whose every call failed SHALL be shown as failed in the transcript, never with the label of a successful edit.

#### Scenario: One failed edit
- **WHEN** the model's only edit of a step fails
- **THEN** the step reads "Edit failed" with the failure mark
