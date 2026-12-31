## MODIFIED Requirements

### Requirement: Privado keeps every connection on this computer
With Privado on, the app SHALL NOT connect to any destination outside this computer. Every file that opens connections SHALL ask one egress gate first, with what the connection is for. The gate SHALL let through only this computer (`localhost` and loopback addresses), the download of a built-in model, and web search as the next requirement allows. The gate SHALL be asked again before every request of an open session and for every address a redirect leads to.

#### Scenario: Web search in Privado
- **WHEN** Privado is on, internet search is not allowed, and the assistant searches the web with the keyless engines or a SearXNG on another machine
- **THEN** no request is sent

#### Scenario: A search engine on this computer
- **WHEN** Privado is on and the chosen engine is a SearXNG at `http://127.0.0.1:8888`
- **THEN** the search is sent to it

#### Scenario: Speech, connectors and updates in Privado
- **WHEN** Privado is on and the person dictates with a cloud service, uses an MCP server elsewhere, or starts the app with automatic update checks on
- **THEN** nothing is sent, and the update check does not run

#### Scenario: A redirect in Privado
- **WHEN** Privado is on and a server on this computer redirects a request to another machine
- **THEN** the second address gets no request, and the refusal says why

## ADDED Requirements

### Requirement: What was prepared before Privado does not start after
A request, a download or a program with the network that was prepared before Privado was turned on SHALL NOT start after it, also when it waited for a key or is a redirect on the same server. A request already sent MAY finish, and a program MAY still start in the moment between the last check and its start.

#### Scenario: Turned on during a turn
- **WHEN** Privado is turned on while a turn with a model elsewhere is running
- **THEN** its next request is not sent, and the chat says that Private is on

### Requirement: This computer is reached directly
A request to an address on this computer SHALL NOT go through a proxy.

#### Scenario: A system proxy
- **WHEN** the system has a proxy and a model on this computer is asked
- **THEN** the request goes to it directly

### Requirement: The Privado switch changes nothing else
Turning Privado on or off SHALL change only that setting, and turning it on SHALL be confirmed after the open sessions with servers elsewhere are closed. Saving any other setting SHALL leave Privado as it is.

#### Scenario: Settings read before the switch
- **WHEN** a screen that was read before Privado was turned on saves another model setting
- **THEN** Privado stays on

### Requirement: A connector's session ends when Privado is turned on
With Privado on, the app SHALL send nothing to a connector's server on another machine: not to sign in or refresh a token, not over a session that was already open, and not to close one. Turning Privado on SHALL close those sessions and leave the ones with servers on this computer open.

#### Scenario: Signing in
- **WHEN** Privado is on and the person connects a server elsewhere that needs signing in
- **THEN** no request is sent, no browser opens, and the refusal says why

#### Scenario: A session that was open
- **WHEN** a session with a server elsewhere is open and the person turns Privado on
- **THEN** the next call is refused and the server gets no further request

### Requirement: Credentials and contents stay on their origin
A request that carries a key or something the person or the model wrote SHALL NOT be repeated on another origin (scheme, host and port) because of a redirect. Only a read with no body, query, user name or header of its own SHALL go on to another origin, and that server SHALL NOT be told which address it came from.

#### Scenario: Another port of the same host
- **WHEN** a call that sends a body is answered with a redirect to another port
- **THEN** that address gets no request, and the caller is told where the redirect leads

#### Scenario: An address with words in it
- **WHEN** a read whose address has a query is redirected to another server
- **THEN** that server gets no request

### Requirement: Isolated code has no network in Privado
With Privado on, code that runs isolated SHALL have no network, whatever the agent's and the code tasks' settings allow, and the app SHALL NOT download or build a container image. An image already on the computer SHALL be used. When Privado changed how a command ran, the chat SHALL say so once, in one sentence. A command the person approves to run outside the isolation is not changed.

#### Scenario: The network is always on for code tasks
- **WHEN** Privado is on, the network setting is "always on" and a code task runs a command
- **THEN** the command has no network and the chat says that Private is on

#### Scenario: The image is not here
- **WHEN** Privado is on and the container image is not on the computer
- **THEN** nothing is downloaded, and the command runs under bubblewrap or is refused as when Podman is missing

### Requirement: Settings that cannot be read count as Privado on
When the file with the model settings exists and cannot be read, every part of the app SHALL act as with Privado on, and the window SHALL show Privado on and say why. With no such file the profile is new and Privado SHALL be off.

#### Scenario: A damaged file
- **WHEN** the settings file is damaged and a connector elsewhere is called
- **THEN** no request is sent, and Settings shows Private on with the reason

#### Scenario: A new profile
- **WHEN** there is no settings file
- **THEN** Privado is off

### Requirement: Privacy settings that cannot be read are the stricter ones
When the file with the privacy settings exists and cannot be read, the personal-data filter SHALL count as on and new content SHALL be confidential, and Settings SHALL say so where these settings are shown.

#### Scenario: A damaged file
- **WHEN** the privacy settings are damaged and a message with an email address goes to a model elsewhere
- **THEN** the model gets a placeholder, and Settings shows the filter on with the reason
