# connections/mcp-apps Specification

## Purpose

How Cortex hosts MCP Apps views and lets mini apps call approved connections, always through the approval gate.

## Requirements

### Requirement: An MCP server's interface shows in the chat
The app SHALL tell MCP servers it supports the MCP Apps extension (`io.modelcontextprotocol/ui`, MIME type `text/html;profile=mcp-app`). When a tool whose definition names a `ui://` resource (`_meta.ui.resourceUri`) finishes without error in a chat, the chat SHALL show that resource's HTML, read from the same server, in a frame with the same `sandbox` attribute as a mini app and a policy that loads nothing from any remote address and opens no connection.

#### Scenario: A tool with an interface
- **WHEN** the model calls a server's tool whose definition points to `ui://dashboard` and the call succeeds
- **THEN** the chat shows the dashboard in a sandboxed frame under the step, and the frame gets the call's arguments and result

#### Scenario: A tool without one
- **WHEN** the model calls a tool with no `_meta.ui`
- **THEN** the chat shows the step as before

#### Scenario: Only the tool's own resource is read
- **WHEN** a view is opened for a tool
- **THEN** the app reads only the resource that tool names, from that tool's server, and refuses one whose MIME type is not `text/html;profile=mcp-app`

#### Scenario: Nothing remote loads
- **WHEN** a server's view, or its resource's `_meta.ui.csp`, names a script, image or address on another host
- **THEN** it is not loaded and no request leaves the computer

### Requirement: A view calls only its own server, through the model's gate
A view's `tools/call` SHALL reach only the server whose tool opened it, SHALL be refused for a tool whose visibility does not include `app`, and SHALL pass the same approval rules, per-tool policy, untrusted-content gate and approval card as the model's calls, in the strictest approval mode for anything that can change something. A view SHALL make at most 30 calls a minute.

#### Scenario: Another server's tool
- **WHEN** a view asks to call a tool that exists only on another server
- **THEN** the call is refused and no server is called

#### Scenario: A model-only tool
- **WHEN** a view calls a tool whose `_meta.ui.visibility` is `["model"]`
- **THEN** the call is refused

#### Scenario: A tool that changes something
- **WHEN** a view calls a tool that is not read-only
- **THEN** the chat shows an approval card, and the tool runs only if the person allows it

#### Scenario: A loop
- **WHEN** a view calls tools more than 30 times in a minute
- **THEN** the further calls are refused until the minute passes

### Requirement: App-only tools are not offered to the model
A tool whose `_meta.ui.visibility` does not include `model` SHALL NOT be offered to the model, from the server's live list or from the cached one.

#### Scenario: An app-only refresh tool
- **WHEN** a server lists `refresh_dashboard` with visibility `["app"]`
- **THEN** the model's tools do not include it, and the server's view can still call it

### Requirement: The host offers only what it supports
The host SHALL answer `ui/initialize` with protocol version `2026-01-26`, the capabilities it supports (server tools and logging, an empty sandbox policy) and the view's context (tool, theme, inline display, locale, time zone), SHALL send the tool's input and result once the view says it is initialized, SHALL follow the view's size changes within limits, and SHALL refuse with "method not found" every other request (links, chat messages, model context, other resources, sampling, display modes).

#### Scenario: Handshake
- **WHEN** a view sends `ui/initialize` and then `ui/notifications/initialized`
- **THEN** it gets the host's result, then `ui/notifications/tool-input` and `ui/notifications/tool-result`

#### Scenario: Opening a link
- **WHEN** a view sends `ui/open-link`
- **THEN** it gets an error and nothing opens
