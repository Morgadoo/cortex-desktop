# Spec Delta

## Purpose

Let a person who has never used an API key make web search work, and keep that offer away from someone who chose Private.

## ADDED Requirements

### Requirement: A free search key can be set up from the app
While the keyless search is chosen and Private is off, Connections, Web search SHALL explain what a search key is, where to get a free one and state its free allowance as true at the time of writing, with a link. A pasted key SHALL be kept, in the credential store, only after one search with it succeeds. Nothing SHALL be contacted before the person presses a button or link.

#### Scenario: The key works
- **WHEN** the person pastes a key and presses the test button, and the service answers
- **THEN** the key is stored and the web search engine becomes that service

#### Scenario: The key is refused
- **WHEN** the service does not accept the key
- **THEN** the app says so in words, and keeps neither the key nor the engine

### Requirement: Private shows no offer of a search service
With Private on, the app SHALL NOT show the key guide or the offer in the failed-search notice.

#### Scenario: A search fails on Private
- **WHEN** a web search fails while Private is on
- **THEN** the notice says that no web pages were used and offers no key
