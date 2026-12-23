# chat/waiting-messages Specification

## Purpose

Keep what a person writes while a reply runs until it is delivered or they remove it, and say truthfully what will happen to it.

## Requirements

### Requirement: A message written during a turn is not lost
A message sent while a turn runs SHALL stay available until the conversation has it, it is sent, or the person removes it. When the turn ends without having taken it, it SHALL be first in the chat's queue, with a way to send, edit and remove it. Editing SHALL keep what is already typed in the message box.

#### Scenario: The reply fails
- **WHEN** the reply fails before the task takes a message the person added to it
- **THEN** the message shows above the message box and can be sent, edited or removed

#### Scenario: Cortex closes
- **WHEN** Cortex closes in the middle of a reply and is opened again
- **THEN** the messages the task had not taken are in that chat's queue, and those it had taken are only in the conversation

### Requirement: What is being typed survives closing
Text typed in the message box and not sent SHALL be saved for its chat, or for the new chat, within a second. It SHALL be in the message box when Cortex opens that chat again.

#### Scenario: Cortex closes before it is sent
- **WHEN** the person types a message, does not send it, and Cortex closes a few seconds later
- **THEN** the text is in the same message box after a restart

### Requirement: Nothing waiting goes by itself after trouble
After a turn that failed, was stopped or reached a limit, and after a restart, the queue SHALL wait for the person, also when a later turn answers. The engine SHALL NOT give a later turn a message that an earlier one did not take.

#### Scenario: Continue after a failure
- **WHEN** the person presses Continue after a failure and that turn answers
- **THEN** the messages that waited are still waiting

### Requirement: A queued message goes when the task ends
When a turn answers and its chat's queue is not paused, the next queued message SHALL be sent, also when the person is looking at something else. A message that cannot be sent SHALL be first in the queue again.

#### Scenario: Looking at another chat
- **WHEN** a reply ends in a chat that is not on screen and has a queued message
- **THEN** the message is sent in that chat

### Requirement: A temporary chat leaves nothing on disk
What the person writes in a temporary chat and is not in the conversation yet SHALL be kept in memory only, its first message included. What is sent in one SHALL NOT join the prompt history or the recent files.

#### Scenario: A new chat made temporary
- **WHEN** the person types in a new chat and makes it temporary
- **THEN** the text leaves the window's storage and is still in the message box

#### Scenario: Waiting in a temporary chat
- **WHEN** a message waits in a temporary chat, or its draft is kept while the person looks elsewhere
- **THEN** its text is not in the window's storage

### Requirement: The words say what happens
While a turn runs, the message box SHALL say that Enter adds the message to the task and that Alt+Enter sends it when the task ends. A message on its way SHALL say that it joins at the next step.

#### Scenario: Adding to a running task
- **WHEN** the person presses Enter while a reply runs
- **THEN** a note with the message says that it joins at the next step, until the task has it

### Requirement: A chat without an answer says why
Once opened again, a chat whose last turn left no answer SHALL say how it ended: the plain reason of the failure, that the person stopped it, or that Cortex closed. The service's own words SHALL show only under Details.

#### Scenario: After a failure and a restart
- **WHEN** a reply failed because the service was busy and the chat is opened after a restart
- **THEN** its card says that the service is busy, and offers to continue
