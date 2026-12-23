# chat/model-recovery Specification

## Purpose

Let a person finish a reply with another model when the one that was answering cannot, without losing the work already done or sending anything where they did not choose to.

## Requirements

### Requirement: A failed reply offers another model
When a reply fails because it ran out of credit, hit a request limit, has no access to the model, may not use the model or region, the service is in trouble or does not answer, the error card SHALL offer "Use another model" next to "Continue". The picker SHALL list the configured models first, SHALL mark the ones that just failed, and choosing one SHALL continue the same reply with it, keeping the work done. The chat SHALL keep the chosen model and the default model SHALL NOT change.

#### Scenario: The profiles all use an empty account
- **WHEN** Fast, Balanced and Smart use a model that answers "Insufficient account balance" and the person has another model
- **THEN** the card offers "Use another model", the failed model is marked, and choosing the other one answers the same message without sending it twice

#### Scenario: A refused key
- **WHEN** the service refuses the API key
- **THEN** the card does not offer another model

### Requirement: Privacy limits what is offered
With Private on, or in a confidential chat, only models on this computer SHALL be offered, and nothing SHALL be sent before the person chooses.

#### Scenario: Private is on
- **WHEN** a model on this computer fails with Private on
- **THEN** no cloud model is listed

### Requirement: No other model
When there is no other model to offer, the card SHALL lead to Settings → Model.

#### Scenario: Only one model
- **WHEN** the only configured model fails
- **THEN** the card offers "Add another model", which opens Settings → Model

### Requirement: An empty account is not retried
A model call answered as out of credit SHALL NOT be made again. It SHALL go to the backup model when one is set, else the reply SHALL fail at once. Rate limits and overloaded services SHALL still be retried.

#### Scenario: Out of credit
- **WHEN** the service answers 429 "insufficient_quota"
- **THEN** the model is called once and no retry notice is shown

#### Scenario: Rate limit
- **WHEN** the service answers 429 "Rate limit reached"
- **THEN** the call is made again with the waiting notice

### Requirement: A failed reply's card has one main action
The text of the card SHALL use the card's whole width. The actions SHALL stand in one row under the text, at one height, with one main action first: using another model when the card offers it, "Continue" otherwise. Copying the error for a report SHALL be under Details.

#### Scenario: An empty account
- **WHEN** a reply fails because the account is out of credit
- **THEN** "Use another model" is the main action, "Continue" stands beside it, and "Copy details" shows when Details is opened

#### Scenario: A narrow window
- **WHEN** the window is 720 px wide
- **THEN** the text still has the card's width and the actions wrap under it

### Requirement: A list of models opens at once
Opening the model menu or the list of another model SHALL show it at once with the models the window knows, without waiting for a server. Who answers on this computer SHALL be asked once per opening, sharing a request already under way, and the list SHALL change only when the answer differs. While nothing is known the list SHALL say that it is looking.

#### Scenario: Two slow servers on this computer
- **WHEN** two servers take almost two seconds each to answer and the person presses "Use another model"
- **THEN** the list is there at once, and the wait for both servers is that of one

#### Scenario: Choosing while it asks
- **WHEN** the person points at a model while the servers have not answered, and their answer is what was shown
- **THEN** nothing in the list moves
