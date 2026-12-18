## ADDED Requirements

### Requirement: The Library lists memories first and groups its tabs
The Library's tabs SHALL come in groups, each after a thin separator: about you (Memories, Instructions, Pages), files (File libraries), abilities (Skills, Workflows) and made in chats (Artifacts, Sources). The Memories tab SHALL list the memories before the knowledge switches.

#### Scenario: The tab order
- **WHEN** the user opens the Library with advanced options on
- **THEN** the tabs read All, Memories, Instructions, Pages | File libraries | Skills, Workflows | Artifacts, Sources

#### Scenario: Memories first
- **WHEN** the user opens the Memories tab
- **THEN** the field to add a memory and the list come before the switches
