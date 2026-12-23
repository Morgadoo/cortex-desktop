## MODIFIED Requirements

### Requirement: Unexplained empty work gets one more chance
Within the turn limits Code SHALL ask once more about an accepted ending that left HEAD and the files unchanged, unless the done-check is off. In a run nobody watches this SHALL be any unexplained ending. In a chat a person watches it SHALL be only a reply that says it changed something. Plan mode, scheduled runs, workers, declined actions, and turns limited to delegation, background processes or work outside the folder are exempt.

#### Scenario: Exploration stops twice
- **WHEN** a task nobody watches ends twice with no edits and no explanation of why changes are unnecessary
- **THEN** only the first ending triggers the empty-diff note

#### Scenario: A question in a chat
- **WHEN** the person asks what a project does and the reply changes no file
- **THEN** the reply stands and the model is not asked again

#### Scenario: A change that is only said
- **WHEN** a reply in a watched chat says that it corrected a file and nothing changed
- **THEN** the model is asked once, and its next ending stands

## ADDED Requirements

### Requirement: A question changes no file
In a chat a person watches, the Code instructions SHALL say that a question gets an answer and changes no file, and that a change the question did not ask for is offered and not made.

#### Scenario: Asking why a test fails
- **WHEN** the person asks why a test fails
- **THEN** the instructions tell the model to give the reason and offer the correction

### Requirement: File searches forgive how a name is written
A search for files by name SHALL ignore case and take brackets as written. A search by name or content SHALL look for the text as written and, when it holds `|`, for each part.

#### Scenario: A name in other letters
- **WHEN** the model searches for `readme` and the folder has `README.md`
- **THEN** the file is found

#### Scenario: One text or another
- **WHEN** the model searches the contents for `despesas|gastos`
- **THEN** lines with either word are found
