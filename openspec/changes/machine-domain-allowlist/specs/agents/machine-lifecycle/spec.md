## REMOVED Requirements

### Requirement: Machines are created locked down, without network by default
**Reason**: R6.12 replaces the on/off network switch with three modes, and a machine never gets a network of its own: "Network turned on" (the container recreated without `--network none`) no longer holds.
**Migration**: Replaced by "Machines are created locked down, with network only through the app's proxy" below, which keeps the scenario "Network off by default" in a new form and replaces "Network turned on" with "Approved domains turned on".

## ADDED Requirements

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
