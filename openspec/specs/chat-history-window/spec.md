# chat-history-window Specification

## Purpose

Keep long chats quick to open and use by loading and rendering the transcript in parts.

## Requirements

### Requirement: Incremental transcript
Chat SHALL open the newest page in chronological order and preserve message identity and reading position while loading older pages.

#### Scenario: Reading back during a reply
- **WHEN** a reader scrolls up during streaming
- **THEN** older turns appear above the same visible anchor and the live reply remains available at the end

#### Scenario: Finding an older message
- **WHEN** search or a jump addresses an unloaded message
- **THEN** Chat loads the necessary history and reveals the requested turn with its original actions
