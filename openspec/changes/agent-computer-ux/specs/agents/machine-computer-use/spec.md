## ADDED Requirements

### Requirement: Page reads and files of an agent with a machine run inside it
For an agent with a machine, page reads SHALL be fetched by the machine through its proxy, so its approved domains apply, and turned to text on the host without running the page; files SHALL be listed, read and written only under the machine's home folder, with no shell between the model and the machine. These replace the host's `browser` and `filesystem` connectors for that agent and count as inside the machine for approvals. Web searches stay with the person's search provider.

#### Scenario: A page outside the list
- **WHEN** an agent with a machine reads a page of a domain that is not approved
- **THEN** the read fails, the person is asked about the domain as for a screen action, and the host never fetches the page

#### Scenario: A path outside the home folder
- **WHEN** the agent asks to read `/etc/passwd` or `../x` in its machine
- **THEN** the call is refused and nothing runs in the machine

#### Scenario: The person's folders
- **WHEN** an agent with a machine was given Files
- **THEN** it is offered the machine's files, not the host's filesystem connector

### Requirement: An agent with a machine writes in the interface language
The prompt of an agent with a machine SHALL name the interface language (the one the message was sent from, else the one the window was last shown in) and ask that everything the person reads, the short notes between actions included, be written in it unless the person writes in another language.

#### Scenario: Portuguese interface
- **WHEN** the interface is in Portuguese and the agent narrates between screen actions
- **THEN** its prompt asks for European Portuguese for those notes
