# projects/chat-cards Specification

## Purpose

Defines the summary card each chat in a project keeps, how it is updated and by which model, the settings that decide whether a chat is shared, and how the cards of a project's other chats reach a chat's prompt.

## Requirements

### Requirement: Each shared project chat keeps an incremental summary card
After a turn in a project chat ends without error or cancellation, the app SHALL update that chat's card in the background from the previous card and the messages after the last one it covers, without sending the earlier messages again. A card SHALL hold the topic, what was decided or found, and open questions, each item with the indexes of the messages it came from.

#### Scenario: Only the new messages are summarised
- **WHEN** a chat's card covers its first four messages and a turn adds two more
- **THEN** the summariser receives the previous card and messages 4 and 5, and not messages 0 to 3

#### Scenario: Items cite their messages
- **WHEN** the summariser says that a decision came from messages 4 and 9 in a chat of six messages
- **THEN** the card keeps that decision citing message 4 only

#### Scenario: Messages were removed
- **WHEN** a card covers ten messages and the chat now has six
- **THEN** the next update starts from message 0 without the old card

### Requirement: Unshared chats get no card
No card SHALL be written for a temporary chat, a chat outside a project, a chat with sharing off, or a chat in a project whose sharing is off.

#### Scenario: Sharing off
- **WHEN** a turn ends in a project chat whose "Share with the project" switch is off
- **THEN** no model is asked and the chat's card does not change

### Requirement: The card is written by a model the user set up, or by a cheap extract
The card SHALL be written by the chat's own model when that model runs on this computer, otherwise by the model the Rápido profile resolves to. When no model resolves, or the model fails or gives an answer that is not a card, the app SHALL update the card with an extract made without a model. Updating a card SHALL NOT contact any service the user did not set up.

#### Scenario: No model available
- **WHEN** no provider is set up and a turn ends in a project chat
- **THEN** the chat gets a card made by the extract, citing the new messages, and no request is sent

#### Scenario: The model answers something else
- **WHEN** the summariser answers text that is not a card
- **THEN** the card is updated by the extract

### Requirement: Projects and chats can stop sharing
A project SHALL have a share mode, `cards` by default or `off`, set by the project settings switch. A chat SHALL have a "Share with the project" switch, on by default, in its ⋯ menu when it is in a project. A chat with sharing off SHALL NOT be given to any other chat.

#### Scenario: A chat leaves the sharing
- **WHEN** chat A in a project has a card and the user turns off "Share with the project" in A's menu
- **THEN** the next turn in another chat of the project has nothing from A in its prompt

#### Scenario: The chat tools skip it
- **WHEN** chat A has sharing off and another chat calls `search_chats` with words from A, or `read_chat` with A's id
- **THEN** the search does not list A and the read is refused

#### Scenario: The project stops sharing
- **WHEN** the project's share mode is off
- **THEN** no chat of the project receives other chats' cards

### Requirement: A project chat receives its siblings' cards within a budget
A turn in a chat that belongs to a project whose share mode is `cards` SHALL add to its system prompt the cards of the project's other shared chats, most recent first, each naming the chat it came from, within a budget of 1,200 tokens as the context view measures them; cards that do not fit SHALL be left out and counted. A chat outside the project SHALL NOT receive them.

#### Scenario: The Alfama case
- **WHEN** chat A of a project decided "ficamos em Alfama" and the user asks in a new chat B of the same project where they are staying
- **THEN** B's prompt contains A's card with the decision and A's title, and B can answer and name A

#### Scenario: Another project's chat
- **WHEN** a chat in another project, or in no project, starts a turn
- **THEN** its prompt contains none of the cards

#### Scenario: Too many cards
- **WHEN** the project's other chats have more cards than fit in 1,200 tokens
- **THEN** the section stays within 1,200 tokens, keeps the most recent cards, and says how many chats were left out
