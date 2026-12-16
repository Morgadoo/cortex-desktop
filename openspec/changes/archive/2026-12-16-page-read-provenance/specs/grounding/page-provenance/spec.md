# Spec Delta: grounding/page-provenance

## Purpose

Defines the local record of every web page Cortex read: when, from which address, through which path and for which session, kept in a stable, versioned format that later features such as the personal Hub can rely on.

## ADDED Requirements

### Requirement: Every page read is recorded
The app SHALL record one entry for each web page it reads and receives a response for, whether read by the side-panel reader, by the model's page-fetching and page-viewing tools, or by saving a page to a library.

#### Scenario: The model fetches a page
- **WHEN** the model's browser tool fetches a page in a chat
- **THEN** an entry is recorded with that chat, the address asked for, the final address, the HTTP status and the time

#### Scenario: The user opens a source in the reader
- **WHEN** the user opens a source in the reader panel
- **THEN** an entry is recorded marked as read by the reader

#### Scenario: A fetch that gets no response
- **WHEN** a page cannot be reached and no response arrives
- **THEN** no entry is recorded

### Requirement: Stable, versioned record format
Each entry SHALL be one JSON object per line with English keys and a format version, containing the requested and final addresses, status, time, title and content type when known, size when known, a SHA-256 of the text handed on, how it was read, and the chat, agent or run it was read for.

#### Scenario: Reading back an entry
- **WHEN** an entry is written and read back
- **THEN** every field has the value written and the format version is 1

#### Scenario: Unknown version
- **WHEN** the file contains a line with a format version the reader does not know
- **THEN** that line is skipped and the other entries are read

### Requirement: Page reads stay private and local
Entries SHALL be stored only in the user's data folder, encrypted when encryption at rest is on, SHALL NOT include page content, and SHALL NOT include credentials embedded in an address.

#### Scenario: Address with credentials
- **WHEN** a page is read from an address containing a user name and password
- **THEN** the recorded addresses contain neither

#### Scenario: Encryption at rest on
- **WHEN** encryption at rest is on and a page is read
- **THEN** the file holding the entry is encrypted on disk

### Requirement: Temporary chats leave no page record
Pages read in a temporary chat SHALL NOT be recorded.

#### Scenario: Fetch in a temporary chat
- **WHEN** the model fetches a page in a temporary chat
- **THEN** no entry is recorded

### Requirement: Retention and erasure
Entries SHALL be kept for twelve months and SHALL be erased together with the activity log when the user clears it.

#### Scenario: Clearing the activity log
- **WHEN** the user confirms clearing the activity log in Settings → Profile
- **THEN** every page-read entry is removed from the computer

#### Scenario: Old months
- **WHEN** entries older than twelve months exist and a new entry is recorded
- **THEN** the months older than twelve are removed
