## ADDED Requirements

### Requirement: A reply addresses the person as the interface does
Where the app's translation has chosen a form of address and models were seen to mix it with another (Portuguese "tu", German "du"), the request SHALL say which form to use, in one sentence, and SHALL let the person's own form or instructions come first. In the other languages the request SHALL say nothing about it.

#### Scenario: A question in Portuguese
- **WHEN** the reply's language is European Portuguese and the person writes without a form of address
- **THEN** the request asks for "tu"

#### Scenario: The person uses the other form
- **WHEN** the person writes "você" or asks for it in their instructions
- **THEN** the request tells the model to use "você"

#### Scenario: Another language
- **WHEN** the interface is in English, Spanish, French or Arabic
- **THEN** the request has no sentence about how to address the person

### Requirement: Text shown when something is empty is translated
The string catalogue SHALL list the interface text that the source gives as a fallback for a missing value, and the interface SHALL show it in the person's language, also in a desktop notification and in a message that Cortex writes for the person.

#### Scenario: Nothing chosen yet
- **WHEN** the interface is in Portuguese and no folder is chosen for syncing
- **THEN** the setting says "Nenhuma pasta escolhida"

#### Scenario: A reply without text ends in the background
- **WHEN** the interface is in Portuguese and a finished reply has no text to quote
- **THEN** the notification says "A tua resposta está pronta."
