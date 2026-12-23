# chat/attachment-receipt Specification

## Purpose

Show who reads an attachment and how much reaches them before it is sent.

## Requirements

### Requirement: Inspect an attachment locally
Chat SHALL show the intended recipient, representation and applicable limits before Send without transmitting content to prepare a preview.

#### Scenario: An extracted document exceeds the limit
- **WHEN** only part of the text is retained
- **THEN** the receipt identifies partial text and the limit

#### Scenario: Remove a recording
- **WHEN** a recording is removed before Send
- **THEN** no transcription request is made

#### Scenario: External speech
- **WHEN** audio or a soundtrack needs remote transcription
- **THEN** the person must authorize that destination before transfer

#### Scenario: Switch conversations
- **WHEN** the person changes chats while reading an attachment
- **THEN** the new chat never receives the attachment or its contents
