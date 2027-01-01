## ADDED Requirements

### Requirement: A step of a trial is made whole or refused
A step that also waits SHALL be made as its action and then the wait. A step with two actions, or with a point that its action does not take, SHALL be refused with the reason before the app is opened.

#### Scenario: A press that also waits
- **WHEN** a step has `press`, `at` and `wait`
- **THEN** the trial presses at that point and then waits, and the report has a line for each

#### Scenario: Two actions in one step
- **WHEN** a step has both `run` and `type`
- **THEN** nothing is tried, and the result names both and asks for two steps

### Requirement: A click on a text that is written again is lost
When the app replaces the text under the pointer while a step presses it, the step SHALL give the app no click, and SHALL say that the click was lost and that the text is written again while it is pressed.

#### Scenario: A label written in every frame
- **WHEN** a step clicks a button whose text the app writes again in every frame
- **THEN** the app gets no click, and the step fails and says why

#### Scenario: Beside the text
- **WHEN** a step presses a place that holds such a text, away from its lines
- **THEN** the app gets the click, as it would from a person

#### Scenario: Written only when it changes
- **WHEN** the app writes the text only when it is another
- **THEN** the click is done

### Requirement: An app that loads itself again keeps what it saved
What an app stores during a trial SHALL be there when the app loads itself again in that trial, and SHALL be gone for the next trial.

#### Scenario: The app reloads
- **WHEN** an app stores a value and then reloads its page during a trial
- **THEN** it reads that value again, as it would for the person

#### Scenario: The next trial
- **WHEN** the same app is tried once more
- **THEN** it finds nothing stored

### Requirement: A known fault is not handed over without one more try
When the last trial of an app that the turn made or changed shows an error, a blank page or a page that stopped answering, and the app was not changed since, the model SHALL be told so once, in the words of the report, and SHALL have a few replies to mend it before it answers.

#### Scenario: The check of the app is over
- **WHEN** the check has used its replies and the last trial says that the app stopped answering
- **THEN** the model still gets its tools once more to mend that fault

#### Scenario: The fault stays
- **WHEN** the model was told of a fault and the next trial shows one again
- **THEN** the turn ends with the model's answer

#### Scenario: Changed since
- **WHEN** the app was changed after the trial that showed the fault
- **THEN** the model is not told of it

### Requirement: A trial that waits too long is not a fault of the app
When the steps of a trial wait or hold keys longer than one trial lasts, the report SHALL say so, and SHALL NOT say that the app stopped answering.

#### Scenario: Steps that wait two minutes
- **WHEN** the waits of a trial add up to more than one trial lasts and its time ends
- **THEN** the report gives both times and advises reaching a late state by code

#### Scenario: An app that hangs
- **WHEN** the steps wait less than that and the app does not answer
- **THEN** the report says that the app stopped answering
