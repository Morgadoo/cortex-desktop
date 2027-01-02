## ADDED Requirements

### Requirement: The reviewer reads what the person wrote earlier
In Automatic, when the person chose a reviewer model, it SHALL get what the person wrote earlier in the chat besides the latest message, newest first, up to 8,000 characters. It SHALL be told that a condition holds until it is taken back and that a permission covers only what it names. Its answer SHALL NOT remove a card that the app's rules ask for.

#### Scenario: A condition said earlier
- **WHEN** the person wrote "Ask me before you delete anything" and later asks to sort the photos
- **THEN** the reviewer reads both when the assistant is about to delete one

#### Scenario: Continue
- **WHEN** the person presses Continue
- **THEN** the reviewer gets the last thing that the person wrote as the request

### Requirement: Only the person's own words count
The earlier messages SHALL hold only what the person wrote in the app in this chat. What a tool, a file, a model, a routine, a messenger, another agent, a link or the app itself wrote SHALL NOT be among them, nor a message whose writer is not known. When such a message came after something that the person wrote, an earlier permission alone SHALL NOT let a step run.

#### Scenario: A message from a messenger
- **WHEN** a message came in from a messenger after the person allowed a step in the app
- **THEN** the step runs without a card only if the reviewer also lets it run without the earlier messages

#### Scenario: A text from a link
- **WHEN** a link fills the message box and the person changes some of it and sends it
- **THEN** that message does not count as the person's words

### Requirement: Earlier words go only where they may
Earlier words SHALL pass what the latest message passes: with Private on, or after the chat read confidential content, none go to a reviewer elsewhere, and the filter of personal data applies. What the person wrote to a model on this computer SHALL NOT go to a reviewer elsewhere. The activity log SHALL count them and SHALL NOT hold their text.

#### Scenario: The chat changed its model
- **WHEN** a chat began with a model on this computer, went on with a cloud model, and the reviewer is a cloud model
- **THEN** the reviewer does not get what was written to the first model

### Requirement: A chat that cannot be read asks
When the saved chat cannot be read, the check SHALL ask with a card instead of deciding without the request.

#### Scenario: A damaged chat file
- **WHEN** the reviewer would be asked about a step and the chat file cannot be read
- **THEN** a card asks, and the reviewer gets nothing
