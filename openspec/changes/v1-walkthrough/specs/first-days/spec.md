## ADDED Requirements

### Requirement: The app says truthfully who receives what
The privacy summary SHALL name every service a web search can reach, and SHALL name a server that
only speaks another maker's protocol by its own address.

#### Scenario: A compatible server with no search service chosen
- **WHEN** a person reads what leaves the computer
- **THEN** the server's address is named without that maker's name, and Wikipedia is listed

### Requirement: A line about a search speaks of the search alone
When only Wikipedia answered a search, the line under the answer SHALL say what the search looked
in, and SHALL NOT claim where the whole answer came from.

#### Scenario: Pages are read after the search
- **WHEN** the search only reached Wikipedia and the answer used another page
- **THEN** the line does not say that only Wikipedia was used

### Requirement: The first model offered is one for talking
The welcome SHALL NOT choose a model made for writing code.

#### Scenario: A server dates a code model newest
- **WHEN** a compatible server lists a code model as its newest model
- **THEN** another known model is chosen, and the code model stays in the list
