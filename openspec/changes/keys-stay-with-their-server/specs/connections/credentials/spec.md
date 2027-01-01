## ADDED Requirements

### Requirement: The email password serves one account
The Email connector SHALL use a saved password only with the servers, ports, encryption and username it was given for. When any of them changes and no password is entered, it SHALL ask for the password and contact no server. The password SHALL be kept with what it was given for and compared with the settings before every connection.

#### Scenario: Another server with the password left blank
- **WHEN** the person changes the IMAP server of a saved account and leaves the password blank
- **THEN** the dialog asks for the password again and the new server is not contacted

#### Scenario: Only the sender address changes
- **WHEN** the person changes only the sender address and leaves the password blank
- **THEN** the saved password is kept

#### Scenario: The settings and the password do not match
- **WHEN** the saved settings name another server than the one the password was given for
- **THEN** no server is contacted, and the person is asked for the password

### Requirement: The key of an OpenAPI server stays with its address
The app SHALL ask for the key of an OpenAPI tool server after showing the address its description names, and SHALL send the key only to that origin, over HTTPS or to this computer. The arguments of a call SHALL NOT change the origin it goes to. A refresh whose description names another origin SHALL be refused while the server has a key, and nothing SHALL change.

#### Scenario: Adding an API that needs a key
- **WHEN** the person adds a server and says that it needs a key
- **THEN** a window shows the address that receives the key before it is entered

#### Scenario: The description moves the server
- **WHEN** a refreshed description names another origin and the server has a key
- **THEN** the refresh is refused with both addresses, and calls still go to the first one

#### Scenario: An address without encryption
- **WHEN** the description names an HTTP address on another machine and the person says that it needs a key
- **THEN** the key is neither saved nor sent

### Requirement: A key in the environment goes to its own service
A provider key found in an environment variable SHALL be used only when the provider's address is the service's own.

#### Scenario: A custom gateway
- **WHEN** a provider has a custom address and no saved key, and its variable is set in the environment
- **THEN** the provider counts as not set up and nothing is sent to that address

### Requirement: A saved key belongs to one server
The key of a model provider, a speech, search, embedding or reranking service, a vector store and a connector SHALL be sent only to the server (scheme, host and port) it was given for, over HTTPS or to this computer. When the address changes and no key is given, the saved key SHALL be removed and the window SHALL say that a key is needed. A save that fails halfway SHALL end with no key that the new address, or another server, can use; the settings MAY then still say that there is one.

#### Scenario: A provider moves
- **WHEN** the person changes a provider's address and leaves the key blank
- **THEN** the new address gets no key, and Settings says that the key was removed

#### Scenario: An address without encryption
- **WHEN** a key is given for an HTTP address on another machine
- **THEN** it is neither saved nor sent, and the person is asked for an HTTPS address
