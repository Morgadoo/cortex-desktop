## ADDED Requirements

### Requirement: The wizard offers the agent its own computer
The wizard's second step SHALL offer "Este agente tem o seu próprio computador" as one choice with a one-line explanation, only when the containers Ligação reports Podman ready; otherwise it SHALL show a short hint with "Ligar o Podman", which opens Ligações. Choosing it SHALL create the agent's machine when the agent is saved, with the build's progress shown on the agent's page.

#### Scenario: Podman is ready
- **WHEN** Podman is ready and the person ticks the choice and creates the agent
- **THEN** the agent is saved, its page opens, and its machine is created there with each build step shown

#### Scenario: Podman is missing
- **WHEN** the containers Ligação does not report Podman ready
- **THEN** step 2 shows the hint and its "Ligar o Podman" button instead of the choice

### Requirement: Web and Files say where they run
The wizard's Web and Files choices SHALL say where they run: on this computer, and, when the agent has its own computer, that sites it uses like a person open in that computer while searches, page reads and the folders the person allows stay on this computer.

#### Scenario: With a machine
- **WHEN** the machine choice is ticked
- **THEN** Web reads "Pesquisa e lê páginas a partir deste computador; os sites que usa como uma pessoa abrem no seu próprio computador" and Files reads "Pastas que permitires neste computador; o seu próprio computador guarda os ficheiros à parte"

### Requirement: The suggested name is short and clean
An agent made from its description alone SHALL be named from the words before the first colon, comma, semicolon, full stop or dash, at most three, without a trailing article or preposition, capitalised.

#### Scenario: A description with a colon
- **WHEN** the description is "Navegador web: usa o Chromium da sua máquina para abrir sites"
- **THEN** the suggested name is "Navegador web"
