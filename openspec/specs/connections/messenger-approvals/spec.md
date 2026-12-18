# connections/messenger-approvals Specification

## Purpose

Sending a waiting approval to the linked messenger and answering it there, without secrets or confidential content, with irreversible actions kept in the app.

## Requirements

### Requirement: A waiting approval can be sent to the linked messenger
When an approval card is waiting, a Telegram account is paired, and "Ask for approval through the messenger" is on, the app SHALL send one message to each paired account, with the agent (or "The assistant"), the task, the tool and the buttons ✅ Approve and ❌ Refuse. The setting SHALL be off by default and shown only with the advanced options.

#### Scenario: The setting is off
- **WHEN** the setting is off
- **THEN** nothing is sent to Telegram

### Requirement: The message holds no secret and no confidential content
The message SHALL NOT contain the call's arguments, its result, or any secret. For a chat that read confidential or restricted content, or while Privado is on, the message SHALL say only that the agent needs approval and to open the app, with no buttons.

#### Scenario: A routine call in a chat
- **WHEN** the setting is on and an agent's chat asks to approve a call whose arguments hold an API key
- **THEN** the paired account gets one message naming the agent, the chat's title and the tool, with Approve and Refuse buttons, and the message does not contain the key or any argument

#### Scenario: A confidential chat
- **WHEN** the chat that asks is marked confidential
- **THEN** the message says only that the agent needs approval and to open the app, without the title, the tool or buttons

### Requirement: Only the linked chat can answer, once
Each button SHALL carry a single-use, unguessable token bound to the approval and to the chat it was sent to. The app SHALL accept an answer only from a paired account in its own chat with a live token, and SHALL refuse a replayed, forged or foreign token. The first decision SHALL win, from the app or the messenger; the other side SHALL follow: the app's card closes, and the message is edited to say how the card was settled.

#### Scenario: Approve from the phone
- **WHEN** the paired account presses Approve on a waiting card
- **THEN** the call runs, the app's card closes and the message says it was approved there

#### Scenario: A replayed token
- **WHEN** the same button is pressed again, or its token is sent from another chat
- **THEN** it is refused and changes nothing

#### Scenario: The app answers first
- **WHEN** the person approves on the app's card and then presses Refuse on the phone
- **THEN** the call runs, the press is refused as no longer waiting, and the message says "Approved in the app"

#### Scenario: Nobody answers
- **WHEN** the card's wait runs out
- **THEN** the message is edited to say it expired and its buttons are removed

### Requirement: Irreversible actions are approved in the app
A call that is irreversible or always asks (it deletes, sends, pays, submits, touches the app's own data, or the Decisor rates it hard to undo or destructive) SHALL NOT be approvable from the messenger unless the advanced setting "Allow irreversible actions from the messenger" is on (off by default, shown with a warning). Its message SHALL say to open the app to approve it, with no buttons.

#### Scenario: Sending an email
- **WHEN** a chat asks to approve `send_email` and the irreversible setting is off
- **THEN** the message has no buttons and says to open the app to approve it

### Requirement: The activity log records where an approval was decided
An approval entry SHALL record the channel it was decided on (`app` or `telegram`), and for the messenger, which chat decided, with the time of the decision.

#### Scenario: Approved from Telegram
- **WHEN** a card is approved from the paired Telegram chat
- **THEN** its approval entry has outcome `approved`, decider `user`, channel `telegram` and that chat's id
