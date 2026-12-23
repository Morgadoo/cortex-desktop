## ADDED Requirements

### Requirement: Cortex's own preparation is not a step of the reply
With advanced options off, a reply SHALL NOT show the calls that only prepare Cortex's own work: looking for tools or putting them away, checking or folding the context, and reading back a saved result. While one of them runs, the live line SHALL say that Cortex is thinking or working. With advanced options on, every call SHALL show.

#### Scenario: A reply that only looked for tools
- **WHEN** advanced options are off and the model looked for tools and then answered in text
- **THEN** the reply shows its text and no line of steps

#### Scenario: Preparation between two searches
- **WHEN** the model searched the web, read a saved result and searched again
- **THEN** one line counts the two searches

#### Scenario: Turning advanced options on
- **WHEN** the person turns advanced options on in that chat
- **THEN** the line of the look-up shows, with its input and result

### Requirement: A step says what is happening in everyday words
Every tool of the app SHALL have a translated name for what it is doing and another for what it did, and a step SHALL use the first only while it runs. A line SHALL NOT show a tool's stored name, and SHALL NOT count "tool calls".

#### Scenario: A page being read
- **WHEN** the model reads a web page
- **THEN** the line says "A ler uma página da Web" while it waits and "Leu uma página da Web" after

#### Scenario: Several kinds of step
- **WHEN** a finished reply searched twice, read three pages and used two other tools
- **THEN** its line names the searches and the pages, and "mais 2 passos"

#### Scenario: A program
- **WHEN** the model ran a Python program with advanced options off
- **THEN** its row says "Executou código", with "Python" and the number of lines as details

### Requirement: Raw input and results are an advanced detail
With advanced options off, a step SHALL NOT offer its raw input and result. A step that failed SHALL still show why.

#### Scenario: A page that did not open
- **WHEN** advanced options are off and reading a page failed
- **THEN** opening the step shows the error and not the call's input

### Requirement: A line that opens has something to show
A step with nothing under it SHALL be a line without an arrow and without a focus stop.

#### Scenario: One search with no sources kept
- **WHEN** a finished reply has a single step whose result has nothing to show
- **THEN** its line has the step's icon and is not a control
