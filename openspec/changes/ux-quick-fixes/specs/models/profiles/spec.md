## ADDED Requirements

### Requirement: Privado without a model here offers the download
When Privado refuses a turn, the card SHALL offer "Use the local model" only when a model for Equilibrado is on this computer. Without one it SHALL offer to download the model recommended for this computer (Equilibrado's when it fits, else the smallest that fits) with its size, and "Turn off Private".

#### Scenario: First message with Privado on and no model
- **WHEN** Privado is on, no local model is downloaded, and the person sends a message
- **THEN** the card says that nothing was sent and offers "Transferir Qwen3.5 4B (2,7 GB)" (or the model that fits) and "Desligar o Privado", and no "Usar o modelo local"

### Requirement: The download runs in the card and the message is resent
The download's progress SHALL show in the card, and the message SHALL be sent again when it ends. Each backend sentence for a missing model SHALL be shown translated, never as a code or in English.

#### Scenario: The download ends
- **WHEN** the person starts the download from the card
- **THEN** the card shows "A transferir … %", and when it ends the message is sent to the downloaded model

#### Scenario: An errand with no model
- **WHEN** an errand fails with the no-local-model sentence
- **THEN** its toast is in the interface language

### Requirement: The composer shows when Privado is on
While Privado is on, the composer SHALL show a small "Private" mark beside the model. Clicking it SHALL explain Privado in one sentence and link to Settings → Model.

#### Scenario: Privado switched on in the model menu
- **WHEN** the person turns Privado on
- **THEN** the mark appears at once, and disappears when it is turned off
