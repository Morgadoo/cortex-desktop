# chat/answer-widgets Specification

## Purpose

Present validated structured answers as accessible widgets that remain available when a chat is reopened.

## Requirements

### Requirement: One tool shows a widget from a closed catalogue
While "Widgets in answers" is on, every request SHALL offer one tool, `show`, with `kind` and `params`, whose description lists each built kind's parameters on one line. The app SHALL check a call against closed types that refuse unknown fields, and SHALL answer a wrong call with the reason and the kind's expected parameters. One answer SHALL show at most three widgets.

#### Scenario: A chart is asked for
- **WHEN** the model calls `show` with `{"kind":"chart","params":{"type":"bar","labels":["jan","fev","mar"],"series":[{"name":"2026","values":[10,14,9]}]}}`
- **THEN** the call succeeds and the answer shows a bar chart with three bars

#### Scenario: A field the kind does not have
- **WHEN** the model sends a timer with a `sound` field
- **THEN** the call fails with "unknown field" and the line `timer{seconds, label?}`, and nothing is drawn

#### Scenario: A fourth widget in one answer
- **WHEN** the model has shown three widgets since the person's last message and calls `show` again
- **THEN** the call fails and says to give the rest in text

### Requirement: The W1 kinds and their limits
The built kinds SHALL be `chart` (bar, line or pie; 1–60 labels; 1–12 series with one value per label; a pie has one series of non-negative values), `timer` (1 s to 24 h), `clock` (up to 6 IANA zones, none for local time), `countdown` (a date or a local date and time) and `stat` (1–6 figures with label, value, optional unit and change in percent). A kind of a later package (map, weather, events, contact) SHALL be refused as not available yet.

#### Scenario: Values that do not match the labels
- **WHEN** a chart has two labels and a series with one value
- **THEN** the call fails with "1 values for 2 labels"

#### Scenario: A later kind
- **WHEN** the model asks for `weather`
- **THEN** the call fails with "not available yet" and the list of kinds

### Requirement: The model reads one line, not the data
A successful `show` SHALL return one line that says what the person sees (the kind, its title and its size, or a timer's end) and asks the model not to repeat it. It SHALL NOT contain the widget's data. The system prompt SHALL NOT change: the catalogue lives in the tool's description, and with the setting off the tool SHALL leave every request.

#### Scenario: What comes back for a chart
- **WHEN** a bar chart "Vendas" with three labels and one series is shown
- **THEN** the model reads `Shown: bar chart "Vendas" (3 labels, 1 series). Don't repeat what it shows.`

#### Scenario: The cost of a lean request
- **WHEN** a plain "Olá" is sent with widgets on and with them off
- **THEN** the requests differ by at most 250 tokens, only in the tool list

### Requirement: A widget is kept with its chat without a new format
The `show` call and its result SHALL stay in the conversation as any tool call, and the conversation SHALL keep, in an optional `widgets` list, one record per call that drew a widget: its call id, the kind's parameter version, when it was shown, and the person's changes. The conversations format version SHALL stay the same, a chat saved before widgets SHALL load unchanged, and a record with fields this build does not know SHALL still load.

#### Scenario: A chat from before widgets
- **WHEN** a conversation file without `widgets` is opened
- **THEN** it loads, its `show` calls (if any) have no record, and saving it writes no `widgets` field

### Requirement: A timer's changes are checked and kept
The person's changes to a timer SHALL be checked as a timer's state (running until a time, or paused with what is left) before they are kept with its record, and SHALL come back when the chat opens again.

#### Scenario: Pause during a reply
- **WHEN** a person pauses a timer while the reply continues and reopens the chat after it finishes
- **THEN** the timer SHALL show the paused time remaining and a timer with the same call id in another chat SHALL be unaffected

#### Scenario: A state edit fails
- **WHEN** a state edit targets a non-timer or cannot be saved
- **THEN** the app SHALL refuse the edit and tell the person it could not be saved

#### Scenario: A timer paused and the chat opened again
- **WHEN** the person pauses a timer with 4 minutes left and opens the chat again later
- **THEN** the timer shows 4:00, paused

#### Scenario: Something else as a timer's state
- **WHEN** the window sends a state with an unknown status or an extra field
- **THEN** it is refused and the record does not change

### Requirement: Widgets are drawn natively in both themes
The window SHALL draw a widget from its parameters with its own elements (no markup from the model, no `iframe`), in one frame per widget with the kind's icon and title, in the light and dark themes and the glass material, using the motion tokens: one entry, nothing moving at rest but a running timer, nothing at all with Animations off.

#### Scenario: Animations off
- **WHEN** Animations is off and a widget arrives
- **THEN** it appears at once, without movement

### Requirement: Widgets are readable and fail readably
Each widget SHALL be a named region described by its text alternative. Parameters the window cannot draw SHALL show one sentence saying so, with the reason under Details. A refused call that the model then corrected SHALL stay in the activity list.

#### Scenario: Read by a screen reader
- **WHEN** a screen reader reaches the sales chart
- **THEN** it hears a group named by the chart's title, described as "Chart Vendas: jan 10, fev 14, mar 9"

#### Scenario: A widget a newer build saved
- **WHEN** a chat holds a `show` call of a kind this build does not know
- **THEN** the answer shows "Widget not shown" with a sentence and the reason under Details

### Requirement: A widget copies and exports as its facts
Copying an answer SHALL put each widget's text alternative, in the interface's language, where the widget is. Exporting a chat to Markdown SHALL write each shown widget as its facts (a chart's values by label, a timer's length, the figures).

#### Scenario: Exporting a chat with a chart
- **WHEN** a chat with the sales chart is exported as Markdown
- **THEN** the file has the line `**Vendas**: jan 10 €, fev 14 €, mar 9 €` where the widget was

### Requirement: A timer runs, changes and tells when it ends
A timer SHALL count down from when it was shown, offer Pause or Resume, "+1 min" and Restart, keep the person's changes with the chat, announce the end once to screen readers, and show a system notification when it ends while the app runs, whichever chat is open. A timer already over when its chat opens SHALL show when it ended and not notify again.

#### Scenario: Waiting for confirmation
- **WHEN** the model requests a timer
- **THEN** the window SHALL show only a preparation step until a successful result supplies the saved start time, and SHALL enable controls immediately on confirmation, even while the answer continues
- **AND** pending, refused and cancelled calls SHALL have no alarm

#### Scenario: Five minutes for tea
- **WHEN** the person asks for a 5-minute timer and waits
- **THEN** the ring counts down from 5:00, and at the end the timer says when it ended and a notification says the time is up

### Requirement: Widgets can be turned off
Settings → Profile SHALL offer, at the advanced level, "Widgets in answers", on by default. Off, the `show` tool SHALL leave every request and a call to it SHALL be refused; the widgets already in chats stay.

#### Scenario: Turned off
- **WHEN** the person turns "Widgets in answers" off and sends a message
- **THEN** the request has no `show` tool and the system prompt is unchanged
