# vault-daily-templates Specification

## Purpose

Reuse a local vault's daily note naming rules and Markdown templates.

## Requirements

### Requirement: Daily notes and templates
Notes SHALL honor the vault's daily folder, Moment format and template and offer insertion from the configured templates folder.

#### Scenario: Start the day
- **WHEN** today's note is requested
- **THEN** Notes opens the existing file unchanged or creates it once with the configured template using a hash-checked patch

#### Scenario: Insert a template
- **WHEN** a user selects a template
- **THEN** the draft receives its text with date, time and title expanded and the template remains unchanged
