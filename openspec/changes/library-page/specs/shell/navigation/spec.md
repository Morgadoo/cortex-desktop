# Spec Delta: shell/navigation

## REMOVED Requirements

### Requirement: Library holds the former Context items
**Reason**: The Library is now one page (capability `shell/library`), so the interim row of tabs above six separate pages, and the scenario "Reaching Skills" through it, no longer hold.
**Migration**: Replaced by "Library opens one page" below; the Library's own tabs are specified in `shell/library`.

## ADDED Requirements

### Requirement: Library opens one page
The Library entry SHALL open the Library page (capability `shell/library`), and Library SHALL be marked as the current place on any of its tabs, keeping the pillar and list the user came from.

#### Scenario: Reaching Skills
- **WHEN** the user chooses Library and then the Skills tab
- **THEN** the Skills tab of the Library page opens with Library marked as the current place
