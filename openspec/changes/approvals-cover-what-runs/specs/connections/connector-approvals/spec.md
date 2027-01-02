## Purpose

What an approval of a tool that can change stays tied to: a connected server's, or one that the assistant wrote.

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

### Requirement: A yes is kept only while the tool and its connection are on
Before a card is shown, and again after it is answered, the app SHALL check that the tool and its connection are on. When one of them is off, the call SHALL NOT be sent and no approval SHALL be kept.

#### Scenario: The connection is turned off while the card waits
- **WHEN** the person turns a connection off while a card of one of its tools waits, and then answers "Always allow"
- **THEN** the call is not sent, nothing is kept, and after the connection is on again the next call asks

### Requirement: An approval of a written tool is for one version
"Always allow" for a tool that the assistant wrote, and that can use the network or write files, SHALL count only for the version it was given to. After the tool changes, or an earlier version is brought back, its next call SHALL ask, also when the person approved the new version itself. A tool that cannot be read or checked SHALL have no such approval, and one that does not say what version it was for SHALL ask once more.

#### Scenario: The same version
- **WHEN** the person chose "Always allow" for a written tool and the chat uses it again
- **THEN** that choice covers the call

#### Scenario: A new version
- **WHEN** the assistant writes the tool again, the person approves the new version, and the chat uses it
- **THEN** its next call asks

#### Scenario: An earlier version
- **WHEN** an earlier version is brought back from the history
- **THEN** its next call asks

#### Scenario: Allowed before this rule
- **WHEN** the choice was kept without the version it was for
- **THEN** the next call asks once

### Requirement: A call that may have arrived is not repeated
When the connection is lost after a call was sent, breaks while it is being sent, or gives no answer in time, the app SHALL repeat it only if the tool says that it only reads and the app believes that server about its tools. Otherwise the assistant SHALL be told that it may have taken effect.

#### Scenario: Lost after sending
- **WHEN** the connection drops while a message is being sent
- **THEN** the server gets that call once, and the result says to check before trying again

#### Scenario: No answer in time
- **WHEN** a call that can change something gets no answer in time
- **THEN** it is not sent again, and the result says that it may have taken effect

#### Scenario: A server added by hand that says its tool only reads
- **WHEN** a call to that tool gets no answer
- **THEN** it is not sent again, and the result says that it may have taken effect

#### Scenario: A server that had stopped
- **WHEN** a server's program ended since its last call
- **THEN** it is started again and the call is made once

### Requirement: Only a verified address makes a catalogue server trusted
What a server says about its own tools SHALL be believed only when it is a catalogue entry reached over HTTPS. The scheme and the host of its address SHALL be compared without case, and the path and the query exactly.

#### Scenario: A catalogue entry on this computer
- **WHEN** the person adds the catalogue's Grafana at `http://localhost:8000/mcp`
- **THEN** its tools ask as those of a server added by hand, also the ones that say they only read
