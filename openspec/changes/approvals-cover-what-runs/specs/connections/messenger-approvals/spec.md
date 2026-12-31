## MODIFIED Requirements

### Requirement: Irreversible actions are approved in the app
A call that is irreversible or always asks (it deletes, sends, pays, submits, touches the app's own data, or the Decisor rates it hard to undo or destructive) SHALL NOT be approvable from the messenger unless "Allow irreversible actions from the messenger" is on (advanced, off by default, shown with a warning) and a message from there started the turn, so that the whole step is shown. Any other such message SHALL say to open the app, with no buttons.

#### Scenario: Sending an email
- **WHEN** a chat asks to approve `send_email` and the irreversible setting is off
- **THEN** the message has no buttons and says to open the app to approve it

#### Scenario: A card of the app with the setting on
- **WHEN** the setting is on and a routine or a chat of the app asks to approve `send_email`
- **THEN** the message has no buttons and says to open the app, because it does not say what would be sent or to whom

## ADDED Requirements

### Requirement: The message says why the card asks and what a yes covers
Except for a confidential chat and with Privado on, the message SHALL say, in the words of the app's card, why it asks, what the chat had read from outside, and that the next steps will not ask where a yes covers them. It SHALL NOT say that the next steps will not ask where a yes covers one step only. Its title SHALL be masked as the arguments are. Once the card is settled the message SHALL say only what was asked and how it ended. None of these sentences SHALL come from a model.

#### Scenario: After reading a page
- **WHEN** a chat started from Telegram read a web page and then wants to send an email
- **THEN** the message with the email also says that the chat has read web pages, which other people write

#### Scenario: A yes that lasts
- **WHEN** a card asks once more because the chat read from somewhere else, and any yes covers the next steps there
- **THEN** the message says that the next ones run without asking until the chat reads from somewhere else again

#### Scenario: Isolated commands
- **WHEN** one yes covers the chat's next isolated commands
- **THEN** the message says so

### Requirement: Buttons need the message to show what they allow
A message SHALL have buttons only when it shows what the yes lets happen. A card with hidden characters, one about a site that an agent's machine wants to reach, and a card of the app that asks for any reason other than the approval mode, the person's choice to be asked more often or the agent's "ask first" list, SHALL be answered in the app.

#### Scenario: A setting turned off meanwhile
- **WHEN** the person turns off approvals or irreversible actions in the messenger, or turns Privado on, and then presses a button sent before
- **THEN** nothing is decided, and the answer says to open the app

#### Scenario: Hidden characters
- **WHEN** what a step sends has characters that cannot be seen
- **THEN** the message has no buttons and says that it cannot show all of it

#### Scenario: Content from outside in a card of the app
- **WHEN** a chat of the app read content from outside and a step asks because of it
- **THEN** the message says what the chat had read and has no buttons

#### Scenario: An ordinary step
- **WHEN** a chat in Ask wants to write a file in its folder
- **THEN** the message names the agent, the task and the tool, and has both buttons
