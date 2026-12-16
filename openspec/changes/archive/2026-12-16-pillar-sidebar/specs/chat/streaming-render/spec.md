# Spec Delta: chat/streaming-render

## MODIFIED Requirements

### Requirement: The sidebar is not rebuilt while an answer streams
While an answer streams, the sidebar SHALL be re-rendered only when something it shows changes, such as a turn starting or ending, the chat list, the current view or the pillar in use.

#### Scenario: One long answer
- **WHEN** a single answer of 20,000 characters streams with nothing else happening
- **THEN** the sidebar is rendered at most twice during that answer, once when it starts and once when it ends

#### Scenario: Another chat starts while one streams
- **WHEN** a second chat starts a turn while the first is streaming
- **THEN** the sidebar is rendered and shows both chats as running
