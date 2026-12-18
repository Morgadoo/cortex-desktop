# agents/machine-restore-points Specification

## Purpose

Restore points of an agent machine's home disk: made by the person or automatically before risky moments, restored, listed, deleted and kept within disk space.

## Requirements

### Requirement: A restore point is a labelled copy of the machine's home
A restore point SHALL be a copy of the agent machine's home volume, kept as a Podman volume named `cortex-agent-<id>-snap-<n>` that carries the label `cortex.machine.agent=<id>` and labels for its number, name, trigger and size. The app SHALL find restore points only through Podman's list of volumes with the agent's label, and SHALL never read, write or remove a volume without it.

#### Scenario: Naming and labels
- **WHEN** the first restore point of agent `a1` is created by hand with the name "Before the upgrade"
- **THEN** a volume `cortex-agent-a1-snap-1` exists with the labels `cortex.machine.agent=a1`, `cortex.machine.snapshot=1`, `cortex.machine.snapshot.trigger=manual` and `cortex.machine.snapshot.name=Before the upgrade`

#### Scenario: Someone else's volume
- **WHEN** a volume named `cortex-agent-a1-snap-9` exists without the app's label
- **THEN** it is not listed as a restore point and no command of the app touches it

### Requirement: The copy shares blocks where it can
The copy SHALL share blocks with the home where the filesystem allows, and fall back to a full copy where it does not.

#### Scenario: A filesystem without shared blocks
- **WHEN** the shared copy is refused by the filesystem
- **THEN** the restore point is made with a full copy, if the disk-space rule for a full copy allows it

### Requirement: The person creates a restore point
The agent's Machine section SHALL offer "Criar ponto de restauro" with an optional name. While the copy is made, a running machine SHALL be frozen so the copy holds one moment of the disk, and SHALL resume afterwards whether or not the copy succeeded.

#### Scenario: A running machine
- **WHEN** the person creates a restore point while the machine runs
- **THEN** the machine is paused, the home is copied, the machine is unpaused, and the new point appears in the list with its date, name, size and "By you"

#### Scenario: The copy fails
- **WHEN** the copy fails while the machine is paused
- **THEN** the machine is unpaused, the unfinished volume is removed, and the person sees the error

### Requirement: Automatic restore points at risky moments
The app SHALL create a restore point by itself when the person gives the machine back after taking control, and before the agent's first action of a chat on a machine whose network mode is not "Sem rede". An advanced setting per machine SHALL choose between these risky moments (the default), before every chat's first action whatever the network, and never. An automatic restore point that cannot be made SHALL NOT block the action it precedes, and SHALL be recorded as failed.

#### Scenario: Giving the machine back
- **WHEN** the person holds the machine and presses "Devolver" with the default setting
- **THEN** a restore point with the trigger `give_back` is made before the agent may act again

#### Scenario: One per chat
- **WHEN** the agent acts several times in one chat on a machine with approved domains
- **THEN** one restore point with the trigger `before_run` is made, before the first action

#### Scenario: No network
- **WHEN** the agent acts on a machine in "Sem rede" with the default setting
- **THEN** no restore point is made

#### Scenario: Turned off
- **WHEN** the setting is "Off"
- **THEN** giving back and the agent's actions make no restore point

#### Scenario: It fails
- **WHEN** an automatic restore point cannot be made
- **THEN** the machine is given back, or the agent's action runs, and the activity log has the failed entry

### Requirement: Going back to a restore point
"Voltar a este ponto" SHALL ask for confirmation saying that everything in the machine's home since that point is lost. It SHALL then stop the machine, save the current home as a new restore point with the trigger `before_restore`, replace the home with the chosen point's copy, give the machine a fresh container, and start the machine again if it ran.

#### Scenario: Break and go back
- **WHEN** a file existed when a restore point was made, was then deleted and another file written, and the person goes back to that point
- **THEN** the first file is back and the second is gone

#### Scenario: Undo
- **WHEN** the person has gone back to a point
- **THEN** a restore point "Before going back" holds the state from just before, and going back to it brings that state again

### Requirement: The agent does not act on a disk it saw before
After the person goes back to a restore point, the agent's next action on the machine SHALL NOT run on what it saw before: it is told to look again. An agent that was acting SHALL be left paused until the person resumes it.

#### Scenario: The agent was acting
- **WHEN** the person goes back while the agent is acting on the machine
- **THEN** the agent's running action ends with the machine, and the agent stays paused after the machine restarts

### Requirement: Listing, deleting and retention
The Machine section SHALL list the restore points newest first with the date, name, size and what made each, and the total size, and SHALL let the person delete one after confirming. The app SHALL keep the last 5 automatic restore points per machine by default, removing the oldest first, with an advanced setting from 1 to 20; it SHALL never remove a restore point the person made by hand, nor the one just restored.

#### Scenario: The sixth automatic point
- **WHEN** a machine has five automatic restore points and one made by hand, and a sixth automatic one is made
- **THEN** the oldest automatic point is removed and the one made by hand stays

#### Scenario: Deleting
- **WHEN** the person deletes a restore point and confirms
- **THEN** its volume is removed and the list and total no longer count it

### Requirement: Restore points go with the machine
Destroying a machine, or deleting its agent, SHALL remove the machine's restore points, and the confirmation for destroying SHALL say how many there are.

#### Scenario: Destroy
- **WHEN** the person destroys a machine that has three restore points
- **THEN** the confirmation says its three restore points are deleted too, and afterwards no volume with that agent's label remains

### Requirement: Disk-space guard
The app SHALL refuse to create a restore point, or to go back to one, when less than 1 GiB is free where the machine's volumes are kept, and when a full copy is needed and less than the home's size plus 1 GiB is free. The refusal SHALL say how much is free and how much is needed, and SHALL leave no volume behind.

#### Scenario: Almost full
- **WHEN** 500 MB are free and the person creates a restore point
- **THEN** no volume is created and the person is told how much is free and that 1 GB is needed

### Requirement: Restore points are in the activity log
Creating, going back to and deleting a restore point SHALL each add an entry to the activity log with the agent, the point's number, its name and what made it; a failure SHALL carry its error.

#### Scenario: Create, go back, delete
- **WHEN** the person creates a restore point, goes back to it and deletes it
- **THEN** the activity log has `restore_point_create`, `restore_point_restore` and `restore_point_delete` entries for that agent, and a `restore_point_create` for the point made before going back
