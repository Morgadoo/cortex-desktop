## MODIFIED Requirements

### Requirement: A restore point is a labelled copy of the machine's home
A restore point SHALL be a copy of the agent machine's home volume, kept as a Podman volume named `cortex-agent-<installation>-<id>-snap-<n>` with the machine's two labels and labels for its number, name, trigger and size. The app SHALL find restore points only through Podman's list of volumes with those labels, and SHALL never read, write or remove a volume without them.

#### Scenario: Naming and labels
- **WHEN** the first restore point of agent `a1` is created by hand with the name "Before the upgrade"
- **THEN** a volume whose name ends in `-a1-snap-1` exists with the labels `cortex.machine.agent=a1`, `cortex.machine.snapshot=1`, `cortex.machine.snapshot.trigger=manual` `cortex.machine.snapshot.name=Before the upgrade` and `cortex.machine.install`

#### Scenario: Someone else's volume
- **WHEN** a volume with a point's name exists without the app's labels
- **THEN** it is not listed as a restore point and no command of the app touches it
