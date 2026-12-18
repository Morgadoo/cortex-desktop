## MODIFIED Requirements

### Requirement: The home screen shows four everyday suggestions
The home screen of a plain new chat SHALL show exactly four suggestions of everyday tasks and no "Discover more" while the profile has made nothing yet (no chat, project, agent or scheduled task), in Hoje's "Get started" section. When the welcome's place is known, its suggestion SHALL be the first of the four. Once the person has made something, the suggestions SHALL give way to the Hoje sections.

#### Scenario: No place
- **WHEN** the welcome's first step was skipped and the profile is new
- **THEN** the home screen shows four suggestions

#### Scenario: A place
- **WHEN** the user chose Work in the welcome and the profile is new
- **THEN** the first of the four suggestions is the one about an email to the team, and it is not repeated

#### Scenario: After the first chat
- **WHEN** the person has at least one chat
- **THEN** the home screen shows the Hoje sections and not the four suggestions
