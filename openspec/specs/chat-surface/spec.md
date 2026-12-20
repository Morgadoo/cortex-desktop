# chat-surface Specification

## Purpose

Help people find and read conversations and understand the usage and cost of each chat.

## Requirements

### Requirement: Honest chat totals
The header and usage dialog SHALL show the same chat token total and only fully priced costs, apart from localized context details.

#### Scenario: Missing price
- **WHEN** a chat has unpriced usage
- **THEN** the dialog links to model prices and neither surface shows a monetary total

### Requirement: Chat organization
The chat menu SHALL group exports and secondary actions and the overview SHALL group chats by local day.

#### Scenario: Project assignment
- **WHEN** the person chooses a project
- **THEN** the change saves without a second confirmation and offers Undo

#### Scenario: Code task
- **WHEN** a code chat appears in either layout
- **THEN** a code icon replaces the directory name

### Requirement: Readable conversations
The chat SHALL keep the pinned question outside the scrolling reply and address Portuguese readers informally.

#### Scenario: Long question
- **WHEN** the question scrolls out of sight
- **THEN** a single fading line above the reply lets the reader return to it

### Requirement: Platform context
The assistant SHALL receive the app name, OS, interface language and Cortex feature context.

#### Scenario: Dictation support
- **WHEN** a chat turn starts
- **THEN** the prompt identifies Cortex Desktop, its platform, dictation, voice and connections
