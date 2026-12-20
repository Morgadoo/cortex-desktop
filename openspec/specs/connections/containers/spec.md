# connections/containers Specification

## Purpose

How Cortex finds Podman or Docker for the agents' machines and shows its status in Ligações, without installing or starting anything.

## Requirements

### Requirement: The container engine is detected on request
The app SHALL detect a container engine, Podman or Docker, through its socket, its command line, or the host's command line from inside a Flatpak, toolbox or distrobox, and SHALL report the engine, its version, whether it is rootless, the socket it answered on, and its state: ready, not running, or not installed. Detection SHALL run only when Ligações opens or the person asks to verify, never at app start, and SHALL NOT install anything, start any service, or make a network call.

#### Scenario: Podman through its socket
- **WHEN** `$XDG_RUNTIME_DIR/podman/podman.sock` answers `/version` with a "Podman Engine" component
- **THEN** the engine is Podman with that version, the socket is that path, and the state is ready

#### Scenario: Parsing the command line
- **WHEN** the outputs of `podman version --format json` and `docker version --format json` captured on real computers are parsed
- **THEN** the engine and version are read correctly, and Podman's Docker emulation is read as Podman

#### Scenario: Docker installed but its daemon stopped
- **WHEN** `docker version` prints its client and fails with "Cannot connect to the Docker daemon"
- **THEN** the state is not running, with how to start it as the next step

#### Scenario: Nothing installed
- **WHEN** no socket answers and neither `podman` nor `docker` exists, here or on the host
- **THEN** the state is not installed, with one sentence on how to install Podman on this system

#### Scenario: Not at app start
- **WHEN** the app starts and Ligações is not opened
- **THEN** no detection runs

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

### Requirement: The preferred engine is an advanced setting
The engine SHALL be chosen automatically, Podman first, by default. With "Mostrar opções avançadas" on, the Ligação SHALL offer "Motor de contentores": Automático, Podman or Docker; choosing one engine SHALL ignore the other when detecting.

#### Scenario: Both installed, Docker preferred
- **WHEN** Podman and Docker both answer and the setting is Docker
- **THEN** the Ligação shows Docker as the engine

#### Scenario: Default
- **WHEN** Podman and Docker both answer and the setting was never changed
- **THEN** the Ligação shows Podman

### Requirement: Computer use goes through a screen
Computer use SHALL capture the screen, act on it and read the window in front through one `Screen` interface, with the user's own screen as its only implementation, and its behaviour SHALL NOT change.

#### Scenario: Existing computer-use behaviour
- **WHEN** the existing computer-use tests run
- **THEN** they pass unchanged
