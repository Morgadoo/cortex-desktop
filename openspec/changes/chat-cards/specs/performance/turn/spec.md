# Spec Delta

## ADDED Requirements

### Requirement: Sibling cards without opening other chats
In a project that shares chats, gathering the cards of the project's other chats for a turn SHALL NOT open their conversation files; it SHALL use what was recorded when each of those chats was last saved.

#### Scenario: Cards of eight chats
- **WHEN** a turn runs in a project with eight other chats that have cards and sharing on
- **THEN** the turn opens none of those eight conversation files

#### Scenario: Cards reflect the other chat's latest card
- **WHEN** another chat in the project saves a new card and then a turn starts in this chat
- **THEN** this chat's prompt contains the new card, and preparing the turn reads only that chat's file

## REMOVED Requirements

### Requirement: Project digest without opening other chats
**Reason**: The digest of each sibling chat's last answer is replaced by the chats' summary cards (capability `projects/chat-cards`).
**Migration**: None; the same no-reading guarantee moves to "Sibling cards without opening other chats".
