## Purpose

Name a model as a person knows it, the same way on every screen.

## ADDED Requirements

### Requirement: A model has one readable name
The message box, a reply, a comparison, a run, the activity list and an agent SHALL show the same readable name for a model: the catalogue's, or else one made from the last part of its id. This SHALL also hold for a model that is no longer listed.

#### Scenario: A model behind a gateway
- **WHEN** the chosen model is `lab/gpt-5-mini` from the person's own server
- **THEN** the message box and the reply show "GPT-5 mini"

### Requirement: The full id is where it helps to choose
The full list of models SHALL show the whole id under a name that was made from its last part. With advanced options on, the message box and the replies SHALL give the id in a tooltip.

#### Scenario: Two ids that end alike
- **WHEN** a server offers `lab/gpt-5-mini` and `home/gpt-5-mini`
- **THEN** the full list shows both ids under the same name
