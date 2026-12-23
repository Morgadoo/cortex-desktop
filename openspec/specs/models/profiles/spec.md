# models/profiles Specification

## Purpose

Defines the model profiles Rápido, Equilibrado and Inteligente, the "Privado (no computador)" switch, how a profile becomes the model a turn uses, and how the model picker offers them.

## Requirements

### Requirement: Three model profiles
The app SHALL offer three model profiles, Rápido, Equilibrado and Inteligente, that can be chosen wherever a model can be chosen, and a new installation SHALL start on Equilibrado.

#### Scenario: New installation
- **WHEN** the user has set up a provider and never chose a model
- **THEN** the composer uses Equilibrado

#### Scenario: A profile as an agent's model
- **WHEN** an agent's model is a profile
- **THEN** the agent's turns use the model that profile resolves to

### Requirement: The backend resolves a profile for every turn
The backend SHALL replace a profile with a concrete model before a turn or an errand runs, so that changing the profile changes the model actually used, and SHALL record the concrete model in the conversation.

#### Scenario: Changing profile changes the model
- **WHEN** the user sends a message on Rápido and then another on Equilibrado, with a provider that has a fast and a balanced model
- **THEN** the first turn runs on the fast model and the second on the balanced model

#### Scenario: Errands follow the profile
- **WHEN** the app writes a chat title or translates a message while a profile is chosen
- **THEN** it uses the model the profile resolves to

### Requirement: A profile to model map per cloud provider
Each cloud provider SHALL have a map from profile to model, chosen automatically from the provider's models and overridable by the user per provider, and every profile SHALL resolve to a model whenever the provider has at least one.

#### Scenario: Gateway with its own model ids
- **WHEN** an OpenAI-compatible gateway is set up with the extra models claude-haiku-5-5, claude-sonnet-5-5 and qwen3.8
- **THEN** Rápido uses claude-haiku-5-5, Equilibrado uses claude-sonnet-5-5 and Inteligente uses claude-sonnet-5-5

#### Scenario: A provider without a tier
- **WHEN** the provider has no model that fits a profile
- **THEN** the profile uses the provider's model for the nearest profile

#### Scenario: The user's choice
- **WHEN** an advanced user sets a model id for a profile, even one no listing contains
- **THEN** that profile uses exactly that model with that provider

### Requirement: Privado keeps every profile on this computer
When "Privado (no computador)" is on, each profile SHALL resolve only to a model running on this computer, and a turn SHALL NOT be sent to a cloud provider; when no local model is available the turn SHALL stop with a message saying how to set one up.

#### Scenario: Local models available
- **WHEN** Privado is on and local models of 4, 9 and 26 billion parameters are available
- **THEN** Rápido uses the 4B model, Equilibrado the 9B model and Inteligente the 26B model

#### Scenario: No local model
- **WHEN** Privado is on and no local model is available
- **THEN** the turn ends with a message to set up a local model or turn off Privado, and nothing is sent to a cloud provider

### Requirement: The thinking level follows the profile
A profile SHALL imply a minimum thinking level (none for Rápido, a little for Equilibrado, thinking for Inteligente), applied only where the model can reason, and the composer SHALL NOT show a separate thinking control while a profile is chosen.

#### Scenario: Inteligente on a reasoning model
- **WHEN** the user sends a message on Inteligente and the model can reason
- **THEN** the request asks the model to reason

### Requirement: The picker shows profiles, and the full list only in advanced mode
The model picker SHALL show Automático, the three profiles with the model each one uses and the Privado switch, and SHALL show "Ver todos os modelos" with the full list, and "Comparar modelos…", only when "Mostrar opções avançadas" is on.

#### Scenario: Simple mode
- **WHEN** advanced options are off and the user opens the model picker
- **THEN** it shows Automático, Rápido, Equilibrado, Inteligente and the Privado switch, and no list of models

#### Scenario: Advanced mode
- **WHEN** advanced options are on and the user chooses "Ver todos os modelos"
- **THEN** the full list with search opens, and a model picked there is used for the next turns

#### Scenario: Comparing models
- **WHEN** the user opens the model picker on a new chat with more than one model
- **THEN** "Comparar modelos…" is offered only if advanced options are on

#### Scenario: Choosing Automático
- **WHEN** the person picks Automático in the model picker
- **THEN** the next messages are routed by the Decisor to one of the three profiles

### Requirement: Privado prefers the default models
With "Privado (no computador)" on and no model chosen by the user for a profile, the profile SHALL use an installed model that matches its default (Rápido Qwen3.5-4B, Equilibrado Gemma 4 12B since decision C4, Inteligente Gemma 4 26B-A4B), and otherwise choose by size.

#### Scenario: The default wins over size
- **WHEN** Privado is on and the computer has qwen3.5:2b, qwen3.5:4b, qwen3.5:9b, gemma4:12b, a 14B model and gemma4:26b
- **THEN** Rápido uses qwen3.5:4b, Equilibrado gemma4:12b and Inteligente gemma4:26b

#### Scenario: Without the default, size decides
- **WHEN** Privado is on and no installed model matches a profile's default
- **THEN** that profile is chosen by size as before

### Requirement: Gateway models reason where their maker's model does
A model served by a provider whose catalog does not list it, such as an OpenAI-compatible gateway, SHALL be described (reasoning, tools, context window, name) by the catalog entry of the same model id at the vendor that makes it, when one exists; a model found nowhere SHALL be treated as not reasoning, as before.

#### Scenario: Claude through a gateway
- **WHEN** the gateway is set up as the OpenAI provider with the model claude-sonnet-5-5
- **THEN** the model counts as reasoning, the thinking level is offered, and Inteligente asks it to reason

#### Scenario: An unknown gateway model
- **WHEN** the gateway serves a model id no vendor in the catalog lists
- **THEN** it counts as not reasoning and no reasoning is requested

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

### Requirement: Built-in models work before window setup
The app SHALL register the window's local model folder before dispatching command-line modes and SHALL keep Privado in force without a window.

#### Scenario: An installed model answers a private prompt
- **GIVEN** Privado is on and a built-in chat model is installed
- **WHEN** the person runs `cortex-desktop -p "Hello" --model local/<id>` for that model
- **THEN** the built-in model answers on standard output without a window or a cloud provider
- **AND** the command exits successfully

### Requirement: Quiet optional startup failures
Startup SHALL avoid raw provider error toasts for optional requests.

#### Scenario: Missing endpoint
- **WHEN** a background provider refresh receives 404
- **THEN** the app remains usable without a technical toast

### Requirement: A chat keeps the profile the person chose
When a turn replaces a profile or Automático with a concrete model, the chat SHALL record the choice next to that model. When the chat opens, the composer SHALL show the choice, and the next message SHALL run with it. A model chosen by name SHALL replace the recorded choice.

#### Scenario: Opening a chat again
- **WHEN** the person sends a message on Equilibrado, closes Cortex and opens the chat again
- **THEN** the composer shows Equilibrado, and not the name of the model that answered

#### Scenario: Pinning a model later
- **WHEN** a chat's choice is Inteligente and the person picks a model by name and sends a message
- **THEN** the composer shows that model when the chat opens again

#### Scenario: What answered
- **WHEN** a chat's choice is Rápido and its last reply came from a given model
- **THEN** the chat's records, ratings and spending name that model
