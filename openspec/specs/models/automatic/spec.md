# models/automatic Specification

## Purpose

How the Automático profile routes each message with the Decisor, why it shows its reason, and why personal data never escalates to the cloud.

## Requirements

### Requirement: Automático routes each message with the Decisor
When the chosen model is Automático, the app SHALL ask the Decisor which profile answers (Rápido, Equilibrado or Inteligente) and, when the chosen model runs on this computer and a stronger one is set up, whether the local answer is enough or the message goes to the stronger model. Each decision SHALL be recorded in the Decisor log, except in a temporary chat.

#### Scenario: A simple question
- **WHEN** the person sends "Qual é a capital de Portugal?" on Automático
- **THEN** it is answered by Rápido and the reason says it is a simple question

#### Scenario: A hard question
- **WHEN** the person sends a request with code or that asks for an analysis on Automático
- **THEN** it is answered by Inteligente and the reason says why

#### Scenario: Escalating from a local model
- **WHEN** Automático's chosen model runs on this computer and a decision model says the local model is not enough
- **THEN** the message goes to the stronger model and the reason says it was escalated

#### Scenario: No decision model can answer
- **WHEN** neither a local nor a cloud decision model is available
- **THEN** the keyword heuristics decide as before and the message is not escalated

### Requirement: Personal data never escalates to the cloud from a private or local setup
After the Decisor has chosen, and regardless of its probabilities, a message SHALL NOT go to a cloud model when Privado is on, nor when Automático starts on a model on this computer and the message has sensitive data. It SHALL stay on a model on this computer or, with none, the turn SHALL stop with a sentence saying why.

#### Scenario: Texto com dados pessoais não vai para a cloud
- **WHEN** Automático starts on a local model, a cloud model is set up as the strong one, and the message has a NIF, an IBAN, a phone number, an email or a password
- **THEN** the message is answered by the local model even if the Decisor is certain it should escalate, and the reason says personal data stays on this computer

#### Scenario: Health data flagged by the local decision model
- **WHEN** the message describes someone's illness and the local decision model judges it personal
- **THEN** it stays on this computer

#### Scenario: Privado with no local model
- **WHEN** Privado is on, the message has a NIF and there is no model on this computer
- **THEN** nothing is sent and the turn stops with a sentence that says the message has personal data and how to set up a local model

#### Scenario: Without personal data
- **WHEN** the same local setup gets a message with no personal data and the Decisor says to escalate
- **THEN** the message goes to the cloud model

### Requirement: Sensitive data is what the filter or a local model finds
Sensitive data SHALL be what the privacy filter recognises (emails, phone-shaped numbers including a NIF, IBANs, card numbers, passwords, keys and tokens) or what a local decision model judges personal with probability 0.3 or more. The question SHALL never be sent to a cloud model.

#### Scenario: The question stays local
- **WHEN** the app asks whether a message is sensitive
- **THEN** only the filter and the local decision model are asked, and no cloud model

### Requirement: The reply shows why Automático chose its model
A reply answered on Automático SHALL carry the profile used and a short reason. In simple mode the reason SHALL be behind a small info button by the reply's actions; in advanced mode it SHALL be a small pill. The person SHALL be able to say which profile should have answered; that correction SHALL be recorded in the Decisor log and the calibration refitted.

#### Scenario: Seeing the reason in simple mode
- **WHEN** the person opens the info button by a reply chosen by Automático
- **THEN** it shows the profile and the reason, such as "Rápido — pergunta simples"

#### Scenario: Correcting the choice
- **WHEN** the person picks "Inteligente" under "Should have used" for a reply answered by Rápido
- **THEN** the decision is labelled as corrected to Inteligente in the Decisor log and the pill shows the correction

### Requirement: An explicit choice is not routed
When the person picked a model or a profile, the app SHALL use it as chosen, SHALL NOT ask the Decisor, and SHALL NOT show a route reason.

#### Scenario: A pinned model
- **WHEN** the person sends a message on Inteligente or on a model from the full list
- **THEN** the turn runs on that choice and nothing is added to the Decisor log

### Requirement: An image read outside a turn follows the same privacy rules
With Privado on, or when an image sent to a model outside a turn (library OCR, a recording turned into a skill) is `confidential` or `restricted`, the image SHALL go only to a model on this computer that reads images; with none, the app SHALL send nothing and SHALL say what to do in one sentence. Otherwise the asked model SHALL read it as before.

#### Scenario: Privado with no model here that reads images
- **WHEN** Privado is on, the default model is a cloud model, no model on this computer reads images, and the person adds an image to a library
- **THEN** nothing is sent to any model and the app says that Privado keeps images on this computer and to download the Equilibrado model in Definições → Modelo or turn off Privado

#### Scenario: Privado with a model here
- **WHEN** Privado is on, the default model is a cloud model, a local server runs on this computer, and the person turns a recording into a skill
- **THEN** the screenshots go to the local server's model only

#### Scenario: A confidential image
- **WHEN** new artifacts are confidential, Privado is off and the default model is a cloud model
- **THEN** an image added to a library is read only by a model on this computer, or not at all with a sentence that says why

#### Scenario: A public image with the cloud allowed
- **WHEN** Privado is off and new artifacts are internal or public
- **THEN** the default model reads the image, as before

### Requirement: An errand's backup model stays here with Privado
While Privado is on, the backup model SHALL NOT take over an errand outside a turn unless it runs on this computer.

#### Scenario: The errand's model fails with Privado on
- **WHEN** Privado is on, an errand's model fails and the backup model is a cloud model
- **THEN** the backup model is not tried and the errand reports the first model's error

### Requirement: An image takes the classification of new artifacts
An image read outside a turn SHALL take the classification new artifacts get, so the existing setting "Classification of new artifacts" decides whether it stays on this computer.

#### Scenario: New artifacts are confidential
- **WHEN** the person set new artifacts to confidential and adds an image to a library with Privado off
- **THEN** the image is read only by a model on this computer

### Requirement: Every errand follows Privado
With Privado on, an errand outside a turn (a title, follow-ups, autocomplete, chat cards and the project notebook, memory extraction, agent routing, drafts, rewrites, translations, search answers, the instructions preview, the API server, the weekly evals, the Reviewer) SHALL NOT go to a cloud model. It SHALL run on the model on this computer nearest to Rápido; with none, a background errand SHALL be skipped without an error and one the person asked for SHALL say so in one sentence.

#### Scenario: A title with Privado on and no model here
- **WHEN** Privado is on, the default model is a cloud model, no model runs on this computer, and a chat's first reply ends
- **THEN** nothing is sent to the cloud model and the chat keeps its provisional title, with no error

#### Scenario: A draft the person asked for
- **WHEN** Privado is on, no model runs on this computer, and the person asks for an agent draft
- **THEN** nothing is sent and the app says that Privado keeps it on this computer and to download a model or turn off Privado

#### Scenario: A model here
- **WHEN** Privado is on, the default model is a cloud model and a local server runs on this computer
- **THEN** the errand runs on the local server's model only

### Requirement: Runs nobody watches follow Privado
With Privado on, a scheduled task, a Telegram message, a command-line run and another agent's message SHALL run on the model on this computer nearest to Equilibrado instead of a cloud model; with none, the run SHALL stop before anything is sent and its status or reply SHALL say why.

#### Scenario: A scheduled task on the cloud default
- **WHEN** Privado is on, a scheduled task falls back to a cloud default model and no model runs on this computer
- **THEN** nothing is sent, the task is recorded as failed and the notification says that Privado keeps it on this computer

### Requirement: A cloud model picked by name is refused under Privado
With Privado on, a chat message to a model picked by name that does not run on this computer SHALL be refused before anything is sent, with one sentence and two actions, "Usar o modelo local" and "Desligar o Privado". No setting SHALL allow sending it anyway.

#### Scenario: Sending to a cloud model with Privado on
- **WHEN** Privado is on and the person sends a message on a cloud model picked by name
- **THEN** no request leaves the computer and the chat shows the sentence with "Usar o modelo local" and "Desligar o Privado"

#### Scenario: Using the local model
- **WHEN** the person then chooses "Usar o modelo local"
- **THEN** the message is sent again on Equilibrado, which Privado keeps on this computer

### Requirement: The interface names the choice for what it does
The interface SHALL call the choice that picks a profile for each message "Adaptável" (English "Adaptive"), wherever a model is chosen or its choice is explained. "Automático" SHALL be the name of the approval mode only. This specification keeps calling the choice Automático.

#### Scenario: Both in the composer
- **WHEN** the approval mode is Automático and the profile is picked for each message
- **THEN** the composer shows "Automático" beside the add button and "Adaptável" on the model button
