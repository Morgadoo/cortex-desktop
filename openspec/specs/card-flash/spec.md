# card-flash Specification

## Purpose

Catch paraphrased action requests and drop irrelevant search matches with the installed local Flash reader.

## Requirements

### Requirement: Private action suggestions
The composer SHALL use only the selected installed Flash reader for additional suggestions.

#### Scenario: Reader unavailable
- **WHEN** a lexical miss occurs without Flash
- **THEN** no download or chat request occurs

### Requirement: Bounded local filtering
Accepted searches SHALL filter chats, note excerpts and vault filenames by their own positions.

#### Scenario: Mixed decision batch
- **WHEN** Flash answers the batch
- **THEN** only explicitly relevant candidates are returned in source order
