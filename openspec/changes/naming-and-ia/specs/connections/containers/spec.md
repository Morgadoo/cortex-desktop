## MODIFIED Requirements

### Requirement: The Ligação "Podman / Docker" shows status only
Ligações → Apps SHALL show the Ligação "Podman / Docker" with the engine, version, the state ("Pronto", "Não está a correr", "Não instalado") and one next step, plus a "Verificar" button that detects again; whether it is rootless, how it was reached and the socket SHALL show only with advanced options on. It SHALL give the model no tools. When Podman is ready the only action SHALL be "Verificar".

#### Scenario: Podman ready
- **WHEN** Ligações opens with advanced options on, on a computer with Podman 6.2.1 rootless
- **THEN** the Ligação shows "Podman 6.2.1", rootless, "Pronto", and the button "Verificar"

#### Scenario: Inside a Flatpak without access
- **WHEN** the app runs as a Flatpak and finds no engine
- **THEN** the next step is the one `flatpak override` command that gives the app the Podman socket

#### Scenario: Simple mode
- **WHEN** Ligações opens with advanced options off, on a computer with Podman ready
- **THEN** the Ligação shows "Podman 6.2.1" and "Pronto", without rootless, route or socket path
