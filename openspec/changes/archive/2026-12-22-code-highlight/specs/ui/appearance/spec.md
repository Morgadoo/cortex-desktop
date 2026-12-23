## ADDED Requirements

### Requirement: Optional local syntax highlighting
The app SHALL show plain code immediately and by default enhance visible closed snippets, artifacts, approvals and file diffs using local syntax colours without changing text, metrics, actions or diff markings.

#### Scenario: Streaming code
- **WHEN** a visible fence closes
- **THEN** its code becomes eligible for batched highlighting for the first time

#### Scenario: Plain fallback
- **WHEN** Appearance disables highlighting, the language is unknown or the input exceeds 200 KiB or 5000 lines
- **THEN** the original text remains readable without syntax colours
