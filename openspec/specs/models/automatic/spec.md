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
