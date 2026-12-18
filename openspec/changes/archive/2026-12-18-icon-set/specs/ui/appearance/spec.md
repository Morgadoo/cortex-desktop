## ADDED Requirements

### Requirement: Icons come from one vendored set
The interface SHALL draw every icon from one icon set, Phosphor Icons, copied into the code as path data for the icons it uses; it SHALL NOT load an icon package or font at run time. Every icon name the code uses SHALL exist in the set, so no place falls back to a placeholder.

#### Scenario: A name used in the code
- **WHEN** a page calls `icon('plug')` or a settings section names the icon `palette`
- **THEN** the icon is drawn from the vendored Phosphor glyphs, and the icons test fails if the name is missing

#### Scenario: Adding an icon
- **WHEN** a developer needs a new icon
- **THEN** they add it to `scripts/vendor-icons.mjs` and regenerate `ui/icon-glyphs.ts`, and `--check` fails while the generated file is stale

### Requirement: The selected place shows a filled icon
An icon that has a fill weight SHALL be drawn filled while the element holding it is the current place (`aria-current="page"`), selected (`.active`) or pressed (`aria-pressed="true"`), and outlined otherwise.

#### Scenario: The current pillar
- **WHEN** the user is in Chat
- **THEN** the Chat entry in the sidebar shows the filled chat bubble in the accent colour, and Projetos, Código and Agentes show outlined icons

#### Scenario: A toggled button
- **WHEN** the user rates a reply as good
- **THEN** the thumbs-up button shows the filled thumb

### Requirement: Directional icons mirror in right-to-left languages
Icons that point along the line of text (back, forward, the left and right chevrons, undo, redo, lists, quote and the sidebar toggle) SHALL be mirrored when the interface is right-to-left. Send, an up arrow, SHALL NOT change.

#### Scenario: Arabic
- **WHEN** the interface language is Arabic
- **THEN** the back button's caret points right and the undo arrow turns the other way
