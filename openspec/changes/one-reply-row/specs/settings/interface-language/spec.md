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
