# agents/machine-live-screen Specification

## Purpose

Lets the person watch the screen of an agent's machine live, view only, through a local stream that only the app's own window can reach.

## Requirements

### Requirement: The agent's screen can be watched live
While an agent's machine runs, the agent's page SHALL offer a "Show screen" action that opens the "Agent's screen" panel, showing the machine's screen live and view only. The viewer code SHALL be loaded only when a panel opens. Whether the panel opens by itself when the page shows a running machine SHALL be an advanced per-device setting, off by default.

#### Scenario: Watching the screen
- **WHEN** the person opens the panel of an agent whose machine runs
- **THEN** the panel shows the machine's screen and it updates as the machine's screen changes

#### Scenario: No machine running
- **WHEN** the machine is stopped, missing or Podman cannot be reached
- **THEN** no panel is offered, and a request to open one fails without starting any stream

### Requirement: The stream is reachable only by the app's own window
The bridge SHALL listen only on `127.0.0.1`, on a random port, one listener per panel session, and SHALL accept a WebSocket connection only when the path names the agent, the per-session token matches, and the `Origin` is the app's own window. No port of the machine SHALL be published, and the window's content policy SHALL allow WebSocket connections only to `127.0.0.1`.

#### Scenario: No token or a wrong token
- **WHEN** a client connects without the token or with a different one
- **THEN** the handshake is refused and nothing reaches the machine

#### Scenario: Another origin
- **WHEN** a client presents the right token with a missing or foreign `Origin`
- **THEN** the handshake is refused

#### Scenario: Loopback only
- **WHEN** a session opens
- **THEN** its listener is bound to `127.0.0.1` and the URL names `127.0.0.1`

### Requirement: The token is single-use
After the first accepted connection the session's listener SHALL close; an unused session SHALL expire; opening the panel again SHALL end the earlier session and issue a new token.

#### Scenario: Single use
- **WHEN** a connection was accepted and another one tries the same token
- **THEN** it cannot connect

#### Scenario: Reopening rotates
- **WHEN** the panel is opened again for the same agent
- **THEN** the earlier session ends and the new URL carries a different token

### Requirement: The panel is view only
The bridge SHALL forward to the machine only the messages a viewer needs, SHALL drop key, pointer, clipboard, screen-size and power messages, SHALL remove input extensions from the client's encodings, and SHALL end the stream on any message it cannot read.

#### Scenario: Input is dropped
- **WHEN** the client sends key or pointer events
- **THEN** none of their bytes reach the machine and the screen updates keep flowing

#### Scenario: Unknown message
- **WHEN** the client sends a message type the bridge does not know
- **THEN** the stream ends

### Requirement: The stream ends with the panel or the machine
The stream SHALL end when the panel closes or leaves the page, when the WebSocket closes, when the machine is stopped or destroyed from the app, and when the machine stops by itself.

#### Scenario: Stopping the machine
- **WHEN** the person stops the machine while its panel is open
- **THEN** the stream ends and the panel says so

#### Scenario: Closing the panel
- **WHEN** the person hides the panel
- **THEN** the session ends and its relay into the machine stops

### Requirement: The chat shows the agent's screen beside the steps
A chat of an agent whose machine runs SHALL show the machine's live screen in the chat's side panel, view only, with the control bar and "Assumir controlo", when the chat opens and when a turn of it starts. The person SHALL be able to collapse it, and to bring it back from the chat's header; a collapsed panel SHALL stay collapsed for that chat while the window is open. The same SHALL hold when the chat is opened from Atividade. The stream SHALL end when the panel closes or the chat is left.

#### Scenario: A run in the chat
- **WHEN** the person sends a message to an agent whose machine runs
- **THEN** the side panel shows "Ecrã do agente" live beside the steps, and clicks on it do not reach the machine

#### Scenario: Collapsed
- **WHEN** the person collapses the panel and sends another message in the same chat
- **THEN** the panel stays closed, and the header's "Ecrã do agente" button opens it again

#### Scenario: From Atividade
- **WHEN** the person opens a run of such an agent from Atividade while its machine runs
- **THEN** its chat opens with the screen beside it
