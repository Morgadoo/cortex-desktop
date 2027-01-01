## MODIFIED Requirements

### Requirement: Privado keeps every connection on this computer
With Privado on, the app SHALL NOT connect to any destination outside this computer. What the app itself sends SHALL ask one egress gate first, with what the connection is for; a program of its own that the app starts is asked about before it starts. The gate SHALL let through only this computer (`localhost` and loopback addresses), the download of a built-in model, and web search as the next requirement allows.

#### Scenario: Web search in Privado
- **WHEN** Privado is on, internet search is not allowed, and the assistant searches the web with the keyless engines or a SearXNG on another machine
- **THEN** no request is sent

#### Scenario: A search engine on this computer
- **WHEN** Privado is on and the chosen engine is a SearXNG at `http://127.0.0.1:8888`
- **THEN** the search is sent to it

#### Scenario: Speech, connectors and updates in Privado
- **WHEN** Privado is on and the person dictates with a cloud service, uses an MCP server elsewhere, or starts the app with automatic update checks on
- **THEN** nothing is sent, and the update check does not run

## ADDED Requirements

### Requirement: The gate is asked again at each step
The gate SHALL be asked again before every request of an open session, before every write of a connection that stays open, and for every address a redirect leads to.

#### Scenario: A connection that stays open
- **WHEN** Privado is turned on while live speech, a messenger or an agent's machine has a connection to a server elsewhere
- **THEN** nothing more is written on it

#### Scenario: A redirect in Privado
- **WHEN** Privado is on and a server on this computer redirects a request to another machine
- **THEN** the second address gets no request, and the refusal says why

### Requirement: What was prepared before Privado does not start after
A request, a download or a program with the network that was prepared before Privado was turned on SHALL NOT start after it, also when it waited for a key or is a redirect on the same server. A request already sent MAY finish, and a program MAY still start in the moment between the last check and its start.

#### Scenario: Turned on between two starts
- **WHEN** Privado is turned on while the first of two downloads, or the first of two starts of the browser, is under way
- **THEN** the second one does not start

#### Scenario: Turned on during a turn
- **WHEN** Privado is turned on while a turn with a model elsewhere is running
- **THEN** its next request is not sent, and the chat says that Private is on

### Requirement: This computer is reached directly
A request to an address on this computer SHALL NOT go through a proxy.

#### Scenario: A system proxy
- **WHEN** the system has a proxy and a model on this computer is asked
- **THEN** the request goes to it directly

### Requirement: The Privado switch changes nothing else
Turning Privado on or off SHALL change only that setting, and turning it on SHALL be confirmed after the open sessions of connectors with servers elsewhere are closed. Saving any other setting SHALL leave Privado as it is.

#### Scenario: Settings read before the switch
- **WHEN** a screen that was read before Privado was turned on saves another model setting
- **THEN** Privado stays on

### Requirement: A button in a messenger decides nothing once it may not
A press of an approval button SHALL decide nothing while approvals through that messenger are turned off, or Privado is on.

#### Scenario: A button sent before
- **WHEN** approvals are turned off after a card was sent, and the person presses its button
- **THEN** the call goes on waiting, and the press is answered with a sentence that says that approvals from there are off and where to answer

### Requirement: What is turned off sends nothing more
When a messenger, the email account or a connector is turned off, the app SHALL start no further request to it, also in a call or a reply that is under way.

#### Scenario: Email turned off during a call
- **WHEN** the email account is turned off while a call is signing in
- **THEN** no further command is sent to the server

### Requirement: A connector's session ends when Privado is turned on
With Privado on, the app SHALL send nothing to a connector's server on another machine: not to sign in or refresh a token, not over a session that was already open, and not to close one. Turning Privado on SHALL close those sessions and leave the ones with servers on this computer open.

#### Scenario: Signing in
- **WHEN** Privado is on and the person connects a server elsewhere that needs signing in
- **THEN** no request is sent, no browser opens, and the refusal says why

#### Scenario: A session that was open
- **WHEN** a session with a server elsewhere is open and the person turns Privado on
- **THEN** the next call is refused and the server gets no further request

### Requirement: Credentials and contents stay on their origin
A request that carries a key or something the person or the model wrote SHALL NOT be repeated on another origin (scheme, host and port) because of a redirect. When a chosen search engine answers with such a redirect, the search SHALL NOT go to another service instead.

#### Scenario: Another port of the same host
- **WHEN** a call that sends a body is answered with a redirect to another port
- **THEN** that address gets no request, and the caller is told where the redirect leads

#### Scenario: A search engine that sends searches on
- **WHEN** the chosen search engine answers a search with a redirect to another server
- **THEN** neither that server nor another engine gets the search, and the person is told why

### Requirement: A plain read may go on to another origin
Only a read with no body, query, user name or header of its own SHALL go on to another origin. A redirect to an address with a user name SHALL NOT be followed, on any origin. A header that asks for part of a file MAY be sent on. That server SHALL NOT be told which address the read came from.

#### Scenario: A download at a signed address
- **WHEN** the download of a model is redirected to an address of another server that has a signature in its query
- **THEN** the download goes on there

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
