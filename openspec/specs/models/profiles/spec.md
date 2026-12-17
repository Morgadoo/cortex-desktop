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
