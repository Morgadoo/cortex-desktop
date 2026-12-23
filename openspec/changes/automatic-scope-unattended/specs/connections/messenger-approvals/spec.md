## MODIFIED Requirements

### Requirement: The message holds no secret and no confidential content
The message SHALL NOT contain the call's arguments, its result, or any secret, except where a chat started from the messenger asks in its own chat. For a chat that read confidential or restricted content, or while Privado is on, the message SHALL say only that the agent needs approval and to open the app, with no buttons.

#### Scenario: A routine call in a chat
- **WHEN** the setting is on and an agent's chat asks to approve a call whose arguments hold an API key
- **THEN** the paired account gets one message naming the agent, the chat's title and the tool, with Approve and Refuse buttons, and the message does not contain the key or any argument

#### Scenario: A confidential chat
- **WHEN** the chat that asks is marked confidential
- **THEN** the message says only that the agent needs approval and to open the app, without the title, the tool or buttons

## ADDED Requirements

### Requirement: A chat started from the messenger can ask there
When "Allow irreversible actions from the messenger" is on, a step that needs a yes in a turn started from Telegram SHALL wait for it in that Telegram chat, and in no other. The message SHALL show every argument of the call in full, with the Approve and Refuse buttons. Without the setting the step SHALL be left out, as before.

#### Scenario: Look this up and email it
- **WHEN** the setting is on and a paired person asks from Telegram to look something up and email it to somebody
- **THEN** that chat gets one message with the recipient and the whole text of the email, and it is sent only after Approve

#### Scenario: Refused
- **WHEN** the person presses Refuse
- **THEN** no email is sent and the turn goes on

#### Scenario: No answer
- **WHEN** nobody answers for as long as a card waits in the app
- **THEN** no email is sent, the turn stops, and the reply says that the request had no answer

#### Scenario: Another paired account
- **WHEN** two accounts are paired and one of them asked
- **THEN** the other one gets no message about it, and its press on a copied button is refused

#### Scenario: The setting is off
- **WHEN** "Allow irreversible actions from the messenger" is off
- **THEN** the email is not sent, nothing waits, and the reply says what was not done

### Requirement: Buttons only for what the message shows whole
A message in the chat that asked SHALL carry buttons only when it shows the whole step. When the step's arguments hold a secret or characters that cannot be seen, or do not fit in one message, it SHALL say to open the app, without the arguments and without buttons.

#### Scenario: A long text
- **WHEN** the email is longer than one Telegram message
- **THEN** the message says to open the app to approve it, and has no buttons

#### Scenario: Characters that cannot be seen
- **WHEN** the text to send holds characters that do not show
- **THEN** the message has no buttons, and the card in the app says why
