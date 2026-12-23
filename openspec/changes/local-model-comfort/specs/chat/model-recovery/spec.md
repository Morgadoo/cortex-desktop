## ADDED Requirements

### Requirement: The card of a model on this computer speaks of this computer
When a reply fails on a built-in model or on a model server on this computer, the card SHALL NOT mention a provider or its service. It SHALL say that the model on this computer stopped or could not answer, and what to do about it.

#### Scenario: The built-in server stops
- **WHEN** the built-in model's server ends during a reply
- **THEN** the card says that the model on this computer stopped, and offers to try again or to use another model

#### Scenario: A provider's failure
- **WHEN** a service on the internet fails
- **THEN** the card speaks of the provider, as before
