## MODIFIED Requirements

### Requirement: The gallery lists every artifact of the store
The Library's Artifacts tab SHALL list every artifact in the store whose type is one a person makes (documents, presentations, sheets, apps, images, diagrams, code and the later user types), one card each, newest change first. Skills SHALL be listed only when the person chooses Skills in the Type filter, each with its origin; a skill's card SHALL offer its classification but no Delete.

#### Scenario: Internal types are not listed
- **WHEN** the store holds an artifact of an internal type, such as a skill, and the Type filter is on All types
- **THEN** it does not appear in the gallery

#### Scenario: Skills under the Type filter
- **WHEN** the store holds the skill `weekly-report`, saved by the assistant in the chat "Friday", and the person chooses Skills in the Type filter
- **THEN** a card for `weekly-report` is listed, and its source reads "From the chat Friday"
