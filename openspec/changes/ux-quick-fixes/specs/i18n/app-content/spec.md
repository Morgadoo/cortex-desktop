## ADDED Requirements

### Requirement: Counts are plural pairs
Interface text with a count SHALL be a plural pair translated with every plural form the language needs (Arabic: zero, one, two, few, many, other). A label and a count SHALL NOT be glued into one translated phrase.

#### Scenario: One tool
- **WHEN** a Ligação has one tool and the interface is in Portuguese
- **THEN** it reads "1 ferramenta"

#### Scenario: Ligações tabs
- **WHEN** the person has four apps
- **THEN** the tab shows the name and the count apart, not "O teu 4"

### Requirement: Dates are written as the language writes them
A calendar date shown to the person SHALL be written with `Intl.DateTimeFormat` in the interface language, never as ISO. The built-in models' notes SHALL be in the string catalog.

#### Scenario: A date in Portuguese
- **WHEN** a once-only task runs on 2026-12-18
- **THEN** its schedule shows 18/12/2026, not 2026-12-18

### Requirement: Messages take their own direction
Message paragraphs and the person's own messages SHALL take their direction from their own text (`dir="auto"`).

#### Scenario: Portuguese in the Arabic interface
- **WHEN** a reply in Portuguese is shown with the interface in Arabic
- **THEN** its paragraphs are left to right and end with their full stop on the right
