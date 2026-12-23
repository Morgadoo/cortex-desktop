# chat/search-index Specification

## Purpose

Reduce transcript reads while preserving the results of local cross-chat search.

## Requirements

### Requirement: Incremental search preserves the scan
Search SHALL return the same ordered hits and snippets as the scan, including caller filters, limits and word fallback. It SHALL keep derived data local under existing storage protections.

#### Scenario: History changes
- **WHEN** a chat is saved, renamed or deleted
- **THEN** the next search reflects the new title and messages or omits the deleted chat

#### Scenario: Restricted history
- **WHEN** temporary or caller-excluded chats match
- **THEN** they do not appear or consume result slots

### Requirement: Rebuild without blocking search
The store SHALL rebuild a missing or obsolete candidate index in the background.

#### Scenario: Search during rebuild
- **WHEN** the candidate index is incomplete
- **THEN** the current scan supplies the results
