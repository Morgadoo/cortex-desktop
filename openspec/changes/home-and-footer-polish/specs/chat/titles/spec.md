# Spec Delta: chat/titles

## Purpose

Defines the language of the titles the app writes for new chats.

## ADDED Requirements

### Requirement: Titles are written in the interface language
When the app asks a model for a new chat's title, it SHALL ask for the title in the interface language the message was sent from, when the app knows that language's name; otherwise (no language given, as in agent and scheduled runs, or a language without a known name) it SHALL ask for the message's language.

#### Scenario: Portuguese interface, English message
- **WHEN** the interface is in Portuguese and the user's first message is in English
- **THEN** the title request asks for European Portuguese, and the sidebar lists a Portuguese title

#### Scenario: A run without an interface
- **WHEN** a scheduled agent run starts a new chat
- **THEN** the title request asks for the message's language
