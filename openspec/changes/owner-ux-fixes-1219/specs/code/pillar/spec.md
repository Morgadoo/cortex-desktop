## ADDED Requirements

### Requirement: Repository identity
Código SHALL show the owning project's name and icon when known, otherwise the remote repository name or checkout folder.

#### Scenario: Generic checkout
- **WHEN** an unlinked checkout named repo has a remote ending in garden.git
- **THEN** Código labels it garden
