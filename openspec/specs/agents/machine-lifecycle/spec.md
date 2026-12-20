# agents/machine-lifecycle Specification

## Purpose

How each agent gets its own machine that can be created, started, stopped and destroyed, with at most two running and no network by default.

## Requirements

### Requirement: Each agent has at most one machine, found by its labels
The app SHALL give an agent at most one machine: a container named after the agent with a home volume of its own, both labelled with the agent's id, and the agent SHALL record that it has one. The app SHALL find its machines from those labels, so their state survives an app restart, and SHALL NOT start, stop or remove a container or volume that does not carry its label.

#### Scenario: Create
- **WHEN** the person creates a machine for an agent that has none
- **THEN** the image is ensured, a labelled volume and a labelled container named `cortex-agent-<id>` are created, the agent records the machine, and its state is stopped

#### Scenario: State after a restart
- **WHEN** the app starts again while an agent's container runs
- **THEN** asking for the agent's machine reads the labelled containers and reports it running

#### Scenario: Someone else's container
- **WHEN** a container with the machine's name exists without the label
- **THEN** the app reports an error and does not touch it

### Requirement: Start, stop and destroy
The app SHALL start, stop and destroy an agent's machine on request. Destroying SHALL remove its container and its home volume after the person confirms, and the agent SHALL no longer have a machine.

#### Scenario: Start and stop
- **WHEN** the person starts a stopped machine, then stops it
- **THEN** its state is running, then stopped

#### Scenario: Destroy
- **WHEN** the person confirms destroying the machine
- **THEN** the labelled container and volume are removed and the state is none

### Requirement: At most two machines run at once
The app SHALL NOT run more than two machines at the same time. Starting a machine while two others run SHALL be refused, and the refusal SHALL name the agents whose machines are running.

#### Scenario: A third machine
- **WHEN** two machines run and the person starts a third
- **THEN** it does not start, and the page says that only two machines can run at once and names the two agents

### Requirement: The image is built on demand and old tags are removed
Creating or starting a machine whose image is missing SHALL build it, showing the build's progress on the agent page. After a new image tag is built, the app SHALL remove the older tags of its own image that no container uses.

#### Scenario: Missing image
- **WHEN** a machine is created and the image is missing
- **THEN** the state is building while the image builds, each build step is shown, and the machine is created when it finishes

#### Scenario: Old tags
- **WHEN** a build of a new tag succeeds and an older `localhost/cortex-desktop` tag exists
- **THEN** the older tag is removed

### Requirement: Deleting an agent destroys its machine
Deleting an agent SHALL destroy its machine, and the confirmation SHALL say so.

#### Scenario: Delete an agent with a machine
- **WHEN** the person deletes an agent that has a machine
- **THEN** the confirmation says its machine is destroyed too, and after it the machine's container and volume no longer exist

### Requirement: The agent page shows the machine
The agent's page SHALL show its machine's state (none, building, stopped, running, error, or unavailable without Podman) with the actions that fit it: create, start, stop and destroy. Podman SHALL be asked only when the page opens or an action is taken, never at app start.

#### Scenario: Running
- **WHEN** the agent's machine runs
- **THEN** its page shows "Running" with Stop and Destroy

#### Scenario: No Podman
- **WHEN** Podman cannot be reached
- **THEN** the page says machines need Podman and offers no action

### Requirement: Machines are created locked down, with network only through the app's proxy
A machine SHALL run rootless with the person's user mapped in, with no capability except `CAP_SYS_CHROOT` (which Chromium's sandbox needs), no new privileges, a process limit, and `--network none` in every network mode. Its network mode SHALL be "Sem rede", "Só domínios aprovados" (the default, with an empty list) or "Internet aberta"; entering "Sem rede" SHALL cut the network at once, and leaving it SHALL apply at the next start.

#### Scenario: Network off by default
- **WHEN** a machine is created for an agent
- **THEN** its container is created with `--network none`, `--cap-drop=all`, `--cap-add=SYS_CHROOT`, `no-new-privileges` and `--userns=keep-id`, and nothing outside the machine can be reached until the person approves a domain

#### Scenario: Approved domains turned on
- **WHEN** the person changes a stopped machine from "Sem rede" to "Só domínios aprovados" and starts it
- **THEN** the container is recreated, still with `--network none`, with the relay folder mounted and the proxy settings, and the home volume is kept

#### Scenario: Sem rede
- **WHEN** the agent's mode is "Sem rede"
- **THEN** the container has no relay folder and no proxy settings

### Requirement: Web and Files respect the agent's machine
When the agent has a machine, the turn SHALL use only machine implementations of Web and Files or make these tools unavailable with a reason. No call SHALL fall back to the host, including after restart.

#### Scenario: An agent has broad desktop permissions
- **WHEN** a machine agent requests a host-only file or a domain refused by its machine
- **THEN** neither the host filesystem nor the host browser or search service handles the request, and the interface explains the restriction

#### Scenario: Reopening with a stopped machine
- **WHEN** the app reloads the saved agent and the machine has yet to start
- **THEN** the host-only file and refused domain remain inaccessible through Web and Files
