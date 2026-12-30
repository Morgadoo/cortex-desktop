## ADDED Requirements

### Requirement: A trial of an app can be watched
While the assistant tries an app, the step in the chat SHALL show the copy being tried, which step is made and what it does. The person's pointer, keyboard and own copy of the app SHALL NOT be touched.

#### Scenario: The assistant clicks a button
- **WHEN** a trial makes a click on "Start" while its step is on the screen
- **THEN** the picture shows the app, a drawn pointer goes to that button and marks the click
- **AND** the line says which step it is and that it clicks "Start"

#### Scenario: A key is held
- **WHEN** a step holds W for two seconds
- **THEN** the key and how long are written on the picture while it is held

#### Scenario: A step that shows nothing
- **WHEN** a step runs code in the app
- **THEN** the line says that a value is read or changed in the app, and no pointer is drawn

#### Scenario: The chat is opened in the middle
- **WHEN** the person opens the chat while a trial runs
- **THEN** the step shows the last picture and the current step, and goes on live

### Requirement: Watching does not change a trial
The result of a trial SHALL be the same whether somebody watches or not. Pictures SHALL be left out instead of making the trial wait, and none SHALL be made for the view when no window shows it.

#### Scenario: The window is slow
- **WHEN** a picture is not ready as the next one is taken
- **THEN** the next one is left out and the trial goes on

#### Scenario: Nobody watches
- **WHEN** a trial runs in a routine or with its step off the screen
- **THEN** no picture is made or sent for the view

### Requirement: What was tried stays readable
After a trial, the step SHALL list what was done and how each step went, in the person's language, also in a chat saved before this change.

#### Scenario: One step failed
- **WHEN** a trial ended with a click on a button that is not there
- **THEN** the list shows that step as failed, with the reason, and the others as done
