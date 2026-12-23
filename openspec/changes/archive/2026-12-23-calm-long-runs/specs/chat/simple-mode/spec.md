## ADDED Requirements

### Requirement: Long writing shows how far it is
While the model writes a call that carries code, a page or a file, the status line of the reply SHALL say what is being written and, from five lines on, how many lines are written so far. The page SHALL receive the count only, not the text. A provider that sends its calls whole SHALL show the line without a count.

#### Scenario: A game being written
- **WHEN** the model has written 312 lines of a code run's program
- **THEN** the status line reads "A escrever código… · 312 linhas" and the number grows while the model writes

#### Scenario: A short call
- **WHEN** the model writes a call with one line of text
- **THEN** the status line shows no count

### Requirement: A code run is one line that opens
A code run SHALL show one row with what ran, its number of lines and how it ended, and SHALL show the code when the person opens the row. With advanced options off the row SHALL start closed, also while the code runs; with advanced options on it SHALL be open while the code runs. What the code printed, its pictures and its files SHALL be visible without opening the row.

#### Scenario: 528 lines in simple mode
- **WHEN** advanced options are off and the model runs a program of 528 lines
- **THEN** the chat shows one row with "528 linhas" and none of the code, and a click on it shows the code

#### Scenario: Advanced options on
- **WHEN** advanced options are on and a program is running
- **THEN** its code is open

### Requirement: A plan claims only what the model reported
The plan SHALL tick the steps the model reported as done. It SHALL mark a current step only while the model has reported at least one step as done and no more than four calls have finished since the last update of the plan. Until a step is done, the plan SHALL give its number of steps, not a count of done ones.

#### Scenario: A plan nobody updates
- **WHEN** the model writes a plan of six steps with the first one in progress, and then writes and tests files without updating it
- **THEN** the plan reads "Plano · 6 passos" and marks no step as the current one

#### Scenario: A plan kept up to date
- **WHEN** the model reports two of six steps done and the third in progress
- **THEN** the plan reads "2 de 6 concluídos" and marks the third step

#### Scenario: A plan left behind
- **WHEN** five calls have finished since the last update of the plan
- **THEN** no step is marked as the current one, and the done steps stay ticked

### Requirement: The plan is listed once
A reply SHALL show the plan's list under its latest plan update only, with earlier updates as one line each. While the reply runs, one line above the chat SHALL show the plan's state and open the same list, and the pinned question of that reply SHALL NOT be shown with it.

#### Scenario: A running reply with a plan
- **WHEN** a reply with a plan is running and the person did not open the line above the chat
- **THEN** the list of steps is on the page once

### Requirement: Internal tool names stay out of the way
A look-up of tools, where it is shown (change `plain-steps`), SHALL be one line without the names of the tools found. The names SHALL stay in the step's details.

#### Scenario: Looking for a way to write files
- **WHEN** advanced options are on and the model looks for tools and finds eight
- **THEN** the step reads "Encontrou ferramentas" and lists none of them until its details are opened

### Requirement: A command shows what it ran and what it printed
A finished command SHALL show the command, what it printed and, when it failed or was stopped by its time limit, that it did. Its raw input and result SHALL be shown only with advanced options on. A command that printed nothing SHALL say so.

#### Scenario: A command that worked
- **WHEN** advanced options are off and `sh report.sh` ended well after printing "Report ready."
- **THEN** the step shows `sh report.sh` and "Report ready.", and no JSON

#### Scenario: A command that failed
- **WHEN** a command ended with exit code 2
- **THEN** the step says that it failed and shows what it printed

### Requirement: One step has one title
A run of activity with a single step SHALL show that step's title once.

#### Scenario: One command
- **WHEN** a finished reply ran one command
- **THEN** its line reads "Executou um comando" with the command, and opening it shows the output without repeating the title

### Requirement: What a reply made is in view when it ends
When a reply that made or changed something to open (an app, a document, a sheet, slides or a picture) ends well, or a chat opens on such a reply, the top of the last such card SHALL be in view, unless it is open beside the chat. The view SHALL NOT move for a person who scrolled away, and SHALL NOT return to the card after the person moved the view.

#### Scenario: A game that is ready
- **WHEN** a reply that made an app ends with two paragraphs of text and the person is following it
- **THEN** the app's card is in view from its top, with the text under it

#### Scenario: Reading something else
- **WHEN** the person scrolled up before the reply ended
- **THEN** the view stays where the person left it

#### Scenario: Reading on
- **WHEN** the person scrolls down from the app to the text and writes a message of several lines
- **THEN** the view does not return to the app

#### Scenario: The panel closes
- **WHEN** an app that the reply changed was open beside the chat and the person closes the panel without having scrolled
- **THEN** the app's card is in view in the chat

### Requirement: The chat stays readable beside an open app
In a window narrower than 1200 px, the sidebar SHALL fold to its icons while something is open beside the chat, and SHALL return when it closes. A sidebar that the person opens meanwhile SHALL stay open.

#### Scenario: A window of 1024 px
- **WHEN** an app opens beside the chat in a window of 1024 px
- **THEN** the sidebar shows its icons only, and closing the app brings the sidebar back
