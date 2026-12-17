## ADDED Requirements

### Requirement: The card asks who acts and what it would do
The approval card's question SHALL be one sentence, in the user's language, that names who acts (the assistant, or the agent by its name) and what the call would do in words. A call on an agent's machine SHALL say so. A Ligação's tool SHALL keep its own name, with the Ligação's name. The question SHALL NOT be built from untranslated pieces or show a tool's id as the actor.

#### Scenario: A click inside the agent's machine
- **WHEN** the agent "Preenche Forms", which has a machine, asks to click on its screen and the interface is in Portuguese
- **THEN** the card asks "Permitir que o agente Preenche Forms clique no ecrã da máquina dele?"

#### Scenario: A Ligação's tool in a plain chat
- **WHEN** a chat with no agent asks to run the tool `send_email` of the Ligação Gmail
- **THEN** the card asks "Allow the assistant to use Send email from Gmail?" in the user's language

### Requirement: The card's reasons are translated
Every reason the app gives for asking in every mode (a command that is hard to undo, sending or paying, the app's own data, an action on a machine that does not say what it does) SHALL be shown in the user's language, as part of the card's sentence. A reason written by a model (Auto's check) is shown as written.

#### Scenario: Sending from the machine
- **WHEN** an irreversible action on the agent's machine asks and the interface is in Portuguese
- **THEN** the card reads "Pergunta mesmo no modo atual: envia algo a outras pessoas ou serviços."
