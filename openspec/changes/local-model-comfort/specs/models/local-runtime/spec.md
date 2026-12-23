## ADDED Requirements

### Requirement: The built-in model reads ahead while the person writes
When the person starts to write to a built-in model, the app SHALL have its server read what the message will start with: the same instructions, tools and earlier messages the turn sends, byte for byte, with a reply of one token. Opening a chat SHALL NOT start it. The same request SHALL NOT be read ahead twice by the same server. It SHALL NOT start in power saver mode or while a reply is being written on the built-in server, and SHALL NOT unload another model.

#### Scenario: The first message
- **WHEN** the person types a message to a built-in model and sends it after the server has read ahead
- **THEN** the server reads only the message itself before it answers

#### Scenario: Power saver
- **WHEN** the computer is in power saver mode
- **THEN** nothing is read ahead, and the message is answered as before

#### Scenario: Opening chats
- **WHEN** the person opens three chats and writes in none
- **THEN** the server gets no request

### Requirement: Reading ahead gives way and leaves no trace
Any other request to the built-in model SHALL stop the read ahead first. Reading ahead SHALL NOT change or create a chat, show anything, or count in usage, traces or the activity log. A failure SHALL NOT be shown.

#### Scenario: Sending early
- **WHEN** the person sends while the server is still reading ahead
- **THEN** the read ahead stops, the message goes to the server at once, and what was already read is not read again

#### Scenario: Not sending
- **WHEN** the person writes and then clears the text
- **THEN** no chat, usage or trace shows that anything was read
