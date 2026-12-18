## ADDED Requirements

### Requirement: A Qdrant elsewhere receives no passage with Privado on
When the vector store is a Qdrant whose address is not on this computer (not a loopback address and not `localhost`, the test the Decisor's local tier uses) and Privado is on, the app SHALL send it no passage text, no passage vector and no question vector, SHALL search the vectors cached on this computer instead, and SHALL say so in the search's note. A Qdrant on this computer SHALL be used as before, with Privado on or off.

#### Scenario: Privado on with Qdrant Cloud
- **WHEN** Privado is on, the vector store is a Qdrant at an address that is not on this computer, and a library is searched
- **THEN** that server receives no request, the passages are found from the vectors cached here, and the note says the libraries were searched on this computer

#### Scenario: Privado off with the same address
- **WHEN** Privado is off and the same library is searched
- **THEN** the server receives the passages' text and vectors

#### Scenario: A Qdrant on this computer
- **WHEN** Privado is on and the Qdrant's address is `localhost`, a loopback IPv4 address or `::1`
- **THEN** it receives every library's passages, as before

#### Scenario: A LAN address
- **WHEN** the Qdrant's address is another machine on the local network
- **THEN** it counts as not on this computer

### Requirement: A confidential library never goes to a Qdrant elsewhere
Passages of a `confidential` or `restricted` library SHALL NOT be sent to a Qdrant that is not on this computer, whatever the settings. They SHALL be searched on this computer and merged with the server's hits by score. A library made confidential SHALL be removed from such a server at the next sync.

#### Scenario: Two libraries, one confidential
- **WHEN** Privado is off, the Qdrant is elsewhere, and one library is internal and one confidential
- **THEN** the server receives the internal library's passages and no text or id of the confidential one, and a search still finds the confidential library's passages

#### Scenario: A library becomes confidential
- **WHEN** an internal library already copied to a Qdrant elsewhere is made confidential
- **THEN** the next sync deletes its passages there and sends none of them again

### Requirement: The person knows what a remote Qdrant receives
The settings card SHALL say that Qdrant receives the passages' text and vectors and that a Qdrant elsewhere keeps that copy on someone else's server. Saving a Qdrant that is not on this computer, when it was not already the saved store, SHALL first ask for confirmation, naming the host, the number of libraries and passages that would be copied, the confidential libraries that stay here, and Privado when it is on; declining SHALL keep the saved store.

#### Scenario: Switching to Qdrant Cloud
- **WHEN** the person chooses Qdrant with a Qdrant Cloud address and saves
- **THEN** a dialog says how many libraries and passages Cortex will copy to that host, that it is a copy on someone else's server, and nothing is saved until they confirm

#### Scenario: Saving again
- **WHEN** the same Qdrant address is already saved and the person saves the card again
- **THEN** no dialog is shown

### Requirement: Copies to a Qdrant elsewhere are in the activity log
Before passages are copied to a Qdrant that is not on this computer, the app SHALL record an `egress` entry with the tool `vector_store`, the address's host, and the number of passages and libraries. It SHALL NOT record any passage text, id or vector. A Qdrant on this computer SHALL NOT be recorded as egress.

#### Scenario: A sync to Qdrant Cloud
- **WHEN** one passage of one library is copied to a Qdrant elsewhere
- **THEN** the log holds one `vector_store` egress entry with that host and a count of one, and none of the passage's text
