## ADDED Requirements

### Requirement: The composer names who answers with Privado on
While Privado is on, the composer's model button SHALL name the model on this computer that will answer, and a message sent from the composer SHALL go to that model. A model picked by name that runs elsewhere SHALL give way to the local model nearest to Equilibrado. When no model here can answer, the button SHALL say "No local model" and offer the recommended download, with its size, and "Turn off Private".

#### Scenario: A cloud model chosen and a local model here
- **WHEN** Privado is on, "Claude Haiku 5.5" was chosen and Equilibrado's model is on this computer
- **THEN** the composer shows Equilibrado's local model by name, and the message is answered by it

#### Scenario: No model here
- **WHEN** Privado is on and no local model is downloaded
- **THEN** the composer shows "Sem modelo local", and clicking it offers "Transferir" with the recommended model's size and "Desligar o Privado"

### Requirement: Turning Privado off does not send
"Turn off Private" in the card of a message Privado refused SHALL only turn Privado off. The card SHALL then say that the message has not left this computer and offer one button that names where it would go ("Send to Anthropic"); only that press SHALL send it. An advanced setting, off by default, SHALL let the person turn Privado off and send in one click, from a secondary button that names the destination.

#### Scenario: Turning off from the card
- **WHEN** a message was refused with Privado on and the person presses "Desligar o Privado"
- **THEN** Privado is off, nothing is sent, and the card shows "O Privado está desligado" with "Enviar para Anthropic"

#### Scenario: The one click, by choice
- **WHEN** the person turned on "Desligar o Privado numa mensagem recusada também a envia" and a message is refused
- **THEN** the card offers "Desligar e enviar para Anthropic" as a secondary button, and pressing it turns Privado off and sends the message
