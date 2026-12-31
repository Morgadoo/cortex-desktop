## Purpose

What an approval of a connected server's tool stays tied to.

## ADDED Requirements

### Requirement: An approval is for one server and one tool as it was
An approval of an MCP server's tool, for every chat, for one chat or for a mini app, SHALL count only while the server is at the same address, or is the same program, and lists the tool with the same description. A choice to disable a tool SHALL stay. "Always" on a card SHALL be kept for the tool that the card was about, and for nothing when the tool changed meanwhile. An approval that does not say what it was for SHALL ask once more, whatever the tool declares.

#### Scenario: The address changes
- **WHEN** the person or an edited file points a server with approved tools at another address
- **THEN** each of its tools asks again, and a mini app asks again before it uses the connection

#### Scenario: The tool changes while connecting
- **WHEN** connecting shows that an approved tool changed or is gone
- **THEN** the call is not sent, and the assistant is told to look at the tool again

#### Scenario: The tool changes while the card waits
- **WHEN** a server changes a tool while its card is open, and the person answers "Always allow"
- **THEN** the call is not sent, nothing is kept, and the next call asks

#### Scenario: Approved before this rule
- **WHEN** a tool was set to run without asking by a version that did not keep what it was for
- **THEN** its next call asks once

### Requirement: A call that may have arrived is not repeated
When the connection is lost after a call was sent, breaks while it is being sent, or gives no answer in time, the app SHALL repeat it only if the tool says that it only reads. Otherwise the assistant SHALL be told that it may have taken effect.

#### Scenario: Lost after sending
- **WHEN** the connection drops while a message is being sent
- **THEN** the server gets that call once, and the result says to check before trying again

#### Scenario: No answer in time
- **WHEN** a call that can change something gets no answer in time
- **THEN** it is not sent again, and the result says that it may have taken effect

#### Scenario: A server that had stopped
- **WHEN** a server's program ended since its last call
- **THEN** it is started again and the call is made once

### Requirement: Only a verified address makes a catalogue server trusted
What a server says about its own tools SHALL be believed only when it is a catalogue entry reached over HTTPS. The scheme and the host of its address SHALL be compared without case, and the path and the query exactly.

#### Scenario: A catalogue entry on this computer
- **WHEN** the person adds the catalogue's Grafana at `http://localhost:8000/mcp`
- **THEN** its tools ask as those of a server added by hand, also the ones that say they only read
