## MODIFIED Requirements

### Requirement: Network and image are settings
The network of a code task's commands SHALL follow the session's network (on only for an agent that allows it) by default, with an advanced setting to turn it always on. In Privado it is off. With no image named, a code task's commands SHALL use the agent workbench's image when it is built, else a Fedora 44 image pinned by digest; an advanced setting names another. Both settings SHALL be hidden unless "Mostrar opções avançadas" is on and SHALL be translated into the five languages.

#### Scenario: Default network
- **WHEN** a code task with no agent runs a command and the network setting is at its default
- **THEN** the container runs with `--network none`

#### Scenario: Network always on
- **WHEN** the network setting is "always on" and Privado is off
- **THEN** the container runs without `--network none`

#### Scenario: Network always on in Privado
- **WHEN** the network setting is "always on" and Privado is on
- **THEN** the container runs with `--network none`
