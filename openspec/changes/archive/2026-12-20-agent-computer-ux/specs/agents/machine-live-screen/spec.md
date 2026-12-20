## ADDED Requirements

### Requirement: The chat shows the agent's screen beside the steps
A chat of an agent whose machine runs SHALL show the machine's live screen in the chat's side panel, view only, with the control bar and "Assumir controlo", when the chat opens and when a turn of it starts. The person SHALL be able to collapse it, and to bring it back from the chat's header; a collapsed panel SHALL stay collapsed for that chat while the window is open. The same SHALL hold when the chat is opened from Atividade. The stream SHALL end when the panel closes or the chat is left.

#### Scenario: A run in the chat
- **WHEN** the person sends a message to an agent whose machine runs
- **THEN** the side panel shows "Ecrã do agente" live beside the steps, and clicks on it do not reach the machine

#### Scenario: Collapsed
- **WHEN** the person collapses the panel and sends another message in the same chat
- **THEN** the panel stays closed, and the header's "Ecrã do agente" button opens it again

#### Scenario: From Atividade
- **WHEN** the person opens a run of such an agent from Atividade while its machine runs
- **THEN** its chat opens with the screen beside it
