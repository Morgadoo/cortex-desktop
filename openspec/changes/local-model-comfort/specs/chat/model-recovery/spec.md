## ADDED Requirements

### Requirement: The card of a model on this computer speaks of this computer
When a reply fails on a built-in model or on a model server on this computer, the card, the line shown while the reply is tried again and the notice that a backup model goes on SHALL NOT mention a provider or a service. The card SHALL say that the model on this computer stopped or could not answer, and what to do about it.

#### Scenario: The built-in server stops
- **WHEN** the built-in model's server ends during a reply
- **THEN** the line says that the model on this computer isn't answering while the reply is tried again, and after that the card says that the model stopped, and offers to continue first or to use another model

#### Scenario: A person's own server is busy
- **WHEN** a server on this computer that the person connected answers that it is busy, or that nothing behind it answered
- **THEN** the line says so and keeps to the wait it asked for, because that server may pass requests on to a service

#### Scenario: A provider's failure
- **WHEN** a service on the internet fails
- **THEN** the card speaks of the provider, as before
