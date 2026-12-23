# chat/confidential-outputs Specification

## Purpose

Stop a confidential read from leaving through a later tool call or another indirect recipient.

## Requirements

### Requirement: Confidential reads constrain indirect outputs
Window and CLI turns SHALL prevent mail, external search, MCP, hooks and remote workers from receiving confidential reads or derived text, including on resumed confidential chats. The engine SHALL keep local answers available.

#### Scenario: A local read changes the turn
- **WHEN** a tool returns confidential content and the model requests an indirect output
- **THEN** the result bypasses output hooks and the forbidden destination receives zero calls

#### Scenario: The conversation continues
- **WHEN** a confidential conversation resumes on a local model
- **THEN** message and answer hooks receive nothing and the local model may still answer
