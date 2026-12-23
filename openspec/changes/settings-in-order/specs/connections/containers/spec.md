## MODIFIED Requirements

### Requirement: The Ligação "Podman / Docker" shows status only
Ligações → Apps SHALL show the Ligação "Podman / Docker" when advanced options are on, or when an agent or the code tasks use a container. It SHALL show the engine, version, state ("Pronto", "Não está a correr", "Não instalado"), one next step and a "Verificar" button that detects again; rootless, how it was reached and the socket SHALL show only with advanced options on. It SHALL give the model no tools. When Podman is ready the only action SHALL be "Verificar".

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
- **WHEN** Ligações opens with advanced options off and no agent or code task uses a container
- **THEN** the Ligação does not show, and nothing is detected
