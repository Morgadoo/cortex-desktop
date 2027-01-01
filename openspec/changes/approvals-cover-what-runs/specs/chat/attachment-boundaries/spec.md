## Purpose

Where an attached file begins and ends in a message.

## ADDED Requirements

### Requirement: A file cannot speak as the person
Neither the name nor the text of an attached file SHALL be able to end its block, start another, or be read as a reference that the person made. The app SHALL give the text back to programs, and show it, exactly as it was, with the empty lines at its ends. A reference behind an attachment SHALL NOT be filled in.

#### Scenario: A closing tag in the text
- **WHEN** an attached text has the app's closing tag followed by a request
- **THEN** all of it stays inside the attachment, and a program reads the file as it was

#### Scenario: A closing tag in the name
- **WHEN** the file's name has quotes, angle brackets or line breaks
- **THEN** the message has one attachment

#### Scenario: Files that agents share
- **WHEN** one agent sends another a file with such a text
- **THEN** the same holds
