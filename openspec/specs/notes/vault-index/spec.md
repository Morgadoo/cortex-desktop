# notes/vault-index Specification

## Purpose

Find references across notes and attachments in local folders.

## Requirements

### Requirement: Index Markdown incrementally outside the folder
The engine SHALL retain byte spans, headings, block IDs, callouts, properties, nested tags, aliases, wikilinks, embeds and Markdown links. It SHALL expose backlinks, ambiguous and unresolved targets.

#### Scenario: Duplicate names
- **WHEN** a shortest unique suffix identifies a note with a heading fragment
- **THEN** the backlink belongs to that note and retains the fragment

#### Scenario: Hidden data
- **WHEN** a dot directory contains Markdown
- **THEN** it contributes no records
