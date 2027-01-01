## ADDED Requirements

### Requirement: A trial uses the mouse and the keyboard as a person does
A step that clicks or presses SHALL let go on what is there at that moment, and SHALL click only where the element it pressed is still there. A step that writes SHALL send one letter at a time to the field that has the focus.

#### Scenario: A button that is drawn again while the mouse is down
- **WHEN** a step presses a button and the app replaces it before the mouse is let go
- **THEN** the app gets no click, and the step says that it was lost and why

#### Scenario: A field that loses the focus
- **WHEN** a step writes a name and the app draws the field again after the first letter
- **THEN** the step fails and says after which letters the focus was lost

#### Scenario: A field that keeps the focus
- **WHEN** a step writes in a field that already has text
- **THEN** the new text takes its place, letter by letter

### Requirement: A trial says what it did not show
The report of a trial SHALL say that the app started afresh, and SHALL name the steps that clicked or set values by code.

#### Scenario: Code presses a button
- **WHEN** a `run` step calls `click()` on a button, or sets a value of the app
- **THEN** the report names that step and says that this was not shown to work for the user

#### Scenario: Code only reads
- **WHEN** a `run` step returns values of the app and sets only variables of its own
- **THEN** the report says nothing about it

### Requirement: What a tool cannot find it helps to find
A targeted edit whose text is not in the canvas SHALL be refused with the closest passage, where there is one. A canvas call without an `id` SHALL be taken for the only canvas it can mean. The description of `run_code` SHALL say which common Python packages are there.

#### Scenario: An edit with one wrong word
- **WHEN** the text of an edit differs from the canvas in one word
- **THEN** nothing is saved, and the result shows the lines closest to it with their numbers

#### Scenario: One canvas and no id
- **WHEN** the chat has one canvas and the model sends edits without an `id`
- **THEN** the edits are made in that canvas

#### Scenario: Two canvases and no id
- **WHEN** the chat has two canvases and the model sends edits without an `id`
- **THEN** nothing changes, and the result asks for the `id`

#### Scenario: A computer without pandas
- **WHEN** Python on this computer has none of the common packages
- **THEN** the description of `run_code` says that Python has only its standard library
