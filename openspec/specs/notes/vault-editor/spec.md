# notes/vault-editor Specification

## Purpose

Edit Markdown and navigate the folder from the Library in phase one.

## Requirements

### Requirement: Work in source and reading views
Notes SHALL offer a folder picker, tree, switcher, CodeMirror 6 with link and tag completion, sanitised reading view, backlinks, outline, typed properties and tags.

#### Scenario: Reading view
- **WHEN** a note contains callouts, highlights, comments, links and note or image embeds
- **THEN** show the formatted content with comments hidden and offer comparison on dirty conflicts

### Requirement: Daily notes and templates
Notes SHALL honour the configured folder, date format and template.

#### Scenario: Existing daily note
- **WHEN** today's note exists
- **THEN** open it without inserting the template again
