## RENAMED Requirements

- FROM: `### Requirement: An answer shows four actions and ⋯ in simple mode`
- TO: `### Requirement: An answer shows four actions and ⋯`

## MODIFIED Requirements

### Requirement: An answer shows four actions and ⋯
In Chat and in Code, with advanced options on or off, the row under a finished answer SHALL show Copy, Regenerate (on the last answer), Good, Bad and ⋯, besides the version switcher, the usage and the time. ⋯ SHALL open a menu with named entries for every other action that applies to the answer: fold, bookmark, mark as decision, edit, branch from here, translate, ask about this answer, read aloud and save to vault.

#### Scenario: Actions in simple mode
- **WHEN** advanced options are off and the last answer is shown
- **THEN** its row shows Copy, Regenerate, Good, Bad and ⋯, and ⋯ lists Bookmark, Edit answer, Translate, Ask about this answer and Read aloud with their names

#### Scenario: Translate from ⋯
- **WHEN** the user chooses Translate in the ⋯ menu and then a language
- **THEN** the translation appears under the answer

#### Scenario: Actions in advanced mode
- **WHEN** advanced options are on, or the answer is in a Code session
- **THEN** the row shows the same actions as in simple mode, and ⋯ lists the others with their names
