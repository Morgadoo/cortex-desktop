## ADDED Requirements

### Requirement: An agent with a machine writes in the interface language
The prompt of an agent with a machine SHALL name the interface language (the one the message was sent from, else the one the window was last shown in) and ask that everything the person reads, the short notes between actions included, be written in it unless the person writes in another language.

#### Scenario: Portuguese interface
- **WHEN** the interface is in Portuguese and the agent narrates between screen actions
- **THEN** its prompt asks for European Portuguese for those notes
