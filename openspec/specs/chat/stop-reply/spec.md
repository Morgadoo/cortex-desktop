# chat/stop-reply Specification

## Purpose

How a person stops a streaming reply with the keyboard, and which part of the window answers Esc first.

## Requirements

### Requirement: Esc stops a streaming reply
While the open chat's reply is streaming, Esc SHALL stop it, the same as the stop button, when nothing else answers the key. While that stop is on its way, another Esc SHALL do nothing more to the reply. A hint "Esc to stop" SHALL show beside the stop button, and the button SHALL name the key for assistive technology.

#### Scenario: Stopping a long reply
- **WHEN** a reply is streaming and the person presses Esc in the message box
- **THEN** the reply stops and what was written so far is kept

#### Scenario: A second Esc
- **WHEN** the person presses Esc again before the reply has ended
- **THEN** no second stop is sent

### Requirement: One order decides who answers Esc
Esc SHALL be answered by the first of: a handler that already took it (a field's own Esc such as the slash menu, a suggestion, Vim keys, an inline editor, or the palette clearing its text), an open menu, an open dialog (the command palette is one), a focused field other than the message box, the side panel when the focus is in it, the streaming reply, the side panel. Esc pressed twice SHALL still pause every agent acting on its machine (R6.6), whoever answered each Esc.

#### Scenario: Closing a menu during a reply
- **WHEN** a reply is streaming, the model menu is open and the person presses Esc
- **THEN** the menu closes and the reply goes on

#### Scenario: Closing the palette during a reply
- **WHEN** a reply is streaming, the command palette is open with an empty field and the person presses Esc
- **THEN** the palette closes and the reply goes on

#### Scenario: Esc twice
- **WHEN** an agent acts on its machine and the person presses Esc twice within 600 ms
- **THEN** the agent pauses, as before this change

### Requirement: Esc to stop can be turned off
Settings → Shortcuts and keyboard (advanced) SHALL offer "Esc stops a reply", on by default; off, Esc SHALL leave the reply alone and the hint SHALL not show. The same card SHALL list Esc and Esc twice among the shortcuts.

#### Scenario: Turned off
- **WHEN** the setting is off and the person presses Esc while a reply streams
- **THEN** the reply goes on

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

### Requirement: A coding turn does not end on an empty or announcing reply
In a coding session, once the turn has used a tool, a model reply with no tool call that is empty, or whose text ends announcing a step still to come (a colon or an ellipsis at its end), SHALL NOT be taken as the answer: the next request SHALL tell the model so and the turn SHALL go on. A chat that is not a coding session SHALL keep every reply as its answer.

#### Scenario: A step announced and not made
- **WHEN** the model, after a tool call, replies "Now the crucial test:" with no tool call
- **THEN** the turn goes on and the next request says no tool ran

#### Scenario: An empty reply
- **WHEN** the model replies with no text and no tool call after a tool result
- **THEN** the model is asked to go on

#### Scenario: A chat's answer
- **WHEN** a chat that is not a coding session answers, after a tool call, with a text that ends in a colon
- **THEN** that text is the answer and the turn ends

### Requirement: The notes about such replies are not kept, differ, and are few
The note about an empty or announcing reply SHALL NOT be saved in the conversation, and an empty reply SHALL NOT be saved either. Each note of a turn SHALL be worded differently from the one before it. After three such replies in a row (six in a headless code run), the next one SHALL end the turn; a tool call between them SHALL start the count again, and forty in a whole turn SHALL be the most.

#### Scenario: Nothing of it is saved
- **WHEN** the model makes the announced call after the note
- **THEN** the saved conversation holds neither the note nor an empty message

#### Scenario: Two empty replies in a row
- **WHEN** the model answers the note about an empty reply with another empty reply
- **THEN** the second note's text differs from the first, so the request is not the same twice

#### Scenario: A model that keeps announcing
- **WHEN** the model announces a step four times in a row in the app without calling a tool
- **THEN** the fourth reply ends the turn

#### Scenario: A model that goes back to work each time
- **WHEN** the model of a headless run announces a step seven times over a run, and calls a tool after each note
- **THEN** the seventh announcement gets its note like the first, and the run goes on
