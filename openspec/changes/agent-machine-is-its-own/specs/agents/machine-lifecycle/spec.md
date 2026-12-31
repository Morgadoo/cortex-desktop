## MODIFIED Requirements

### Requirement: Each agent has at most one machine, found by its labels
The app SHALL give an agent at most one machine: a container and a home volume named after the installation and the agent and labelled with both, and the agent SHALL record that it has one. The app SHALL find its machines from those labels, so their state survives a restart. It SHALL NOT start, stop, mount or remove a container or volume without them, another installation's included.

#### Scenario: Create
- **WHEN** the person creates a machine for an agent that has none
- **THEN** the image is ensured, a labelled volume and a labelled container named `cortex-agent-<installation>-<id>` are created, the agent records the machine, and its state is stopped

#### Scenario: State after a restart
- **WHEN** the app starts again while an agent's container runs
- **THEN** asking for the agent's machine reads the labelled containers and reports it running

#### Scenario: Someone else's container
- **WHEN** a container with the machine's name exists without the labels
- **THEN** the app reports an error and does not touch it

#### Scenario: Someone else's volume
- **WHEN** a volume with the name of the machine's home exists without the labels
- **THEN** the app reports an error, and no machine is made with it

#### Scenario: Two installations
- **WHEN** two installations on one computer have an agent with the same id, and one destroys its machine
- **THEN** the other's machine, home and restore points stay as they were

### Requirement: Start, stop and destroy
The app SHALL start, stop and destroy an agent's machine on request. Destroying SHALL remove its container and its home volume after the person confirms, and the agent SHALL no longer have a machine. A request to stop or destroy SHALL close the machine's network and pause its agent at once. When Podman does not confirm the end, the app SHALL say so and while the app runs the agent SHALL stay paused, without network, until the person lets it go on.

#### Scenario: Start and stop
- **WHEN** the person starts a stopped machine, then stops it
- **THEN** its state is running, then stopped

#### Scenario: Destroy
- **WHEN** the person confirms destroying the machine
- **THEN** the labelled container and volume are removed and the state is none

#### Scenario: A stop that fails
- **WHEN** the person stops a running machine and Podman fails
- **THEN** the page says that it failed, the agent stays paused, and the machine gets no network when its state is asked for again

#### Scenario: A removal that fails half way
- **WHEN** the container is removed and Podman then fails to remove the home
- **THEN** the page says that it failed and the agent stays paused

#### Scenario: The agent starts its machine after a failed removal
- **WHEN** a removal failed and the agent asks to start its machine before the person lets it go on
- **THEN** nothing starts, and the agent is told to wait

#### Scenario: A start that waits for a removal
- **WHEN** a start is asked for while the machine is being destroyed
- **THEN** no machine is made, and the agent has none

#### Scenario: The agent asks for a start while the person stops the machine
- **WHEN** the agent's start waits for the person's stop to end
- **THEN** the machine stays stopped, and the agent is told to wait

#### Scenario: A frozen machine
- **WHEN** a copy was cut short and left the machine frozen, and the person stops it
- **THEN** it is stopped
