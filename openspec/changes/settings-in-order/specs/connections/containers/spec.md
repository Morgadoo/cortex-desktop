## MODIFIED Requirements

### Requirement: The Ligação "Podman / Docker" shows status only
Ligações → Apps SHALL show the Ligação "Podman / Docker" when advanced options are on, when an agent has a machine, or when the person comes from something that asks for an engine. It SHALL show the engine, version, state ("Pronto", "Não está a correr", "Não instalado"), one next step and "Verificar", which detects again; rootless, how it was reached and the socket SHALL need advanced options. It SHALL give the model no tools. With Podman ready the only action SHALL be "Verificar".

#### Scenario: Podman ready
- **WHEN** Ligações opens with advanced options on, on a computer with Podman 6.2.1 rootless
- **THEN** the Ligação shows "Podman 6.2.1", rootless, "Pronto", and the button "Verificar"

#### Scenario: Inside a Flatpak without access
- **WHEN** the app runs as a Flatpak and finds no engine
- **THEN** the next step is the one `flatpak override` command that gives the app the Podman socket

#### Scenario: Simple mode
- **WHEN** Ligações opens with advanced options off, on a computer with Podman ready and an agent that uses it
- **THEN** the Ligação shows "Podman 6.2.1" and "Pronto", without rootless, route or socket path

#### Scenario: Nothing uses a container
- **WHEN** Ligações opens with advanced options off and no agent has a machine
- **THEN** the Ligação does not show, and nothing is detected

#### Scenario: The agent wizard asks for Podman
- **WHEN** the person presses "Connect Podman" in the agent wizard, or finds "Podman" in the search of Settings
- **THEN** Ligações opens with the Ligação shown
