## MODIFIED Requirements

### Requirement: The search finds settings at every level
The settings search SHALL find advanced settings whatever the switch, SHALL match a setting's label and keywords in English and in the interface language, with or without accents, SHALL mark a hit as advanced while the switch is off, and choosing an advanced hit SHALL open it with its section's advanced settings shown, without turning the switch on.

#### Scenario: Searching for an advanced setting in Basic
- **WHEN** the switch is off and the user searches for "vault"
- **THEN** Vault is listed, marked "Advanced", and choosing it opens Agents and automation at the Vault card, offering "Always show advanced options", with the switch still off

#### Scenario: Searching for the switch
- **WHEN** the user searches for "advanced"
- **THEN** "Show advanced options" is listed, and choosing it highlights the switch at the foot of the navigation

#### Scenario: Searching in the interface language
- **WHEN** the interface is in Portuguese and the user searches for "programador"
- **THEN** "Sou programador" is listed, marked "Advanced"

#### Scenario: Searching without accents
- **WHEN** the interface is in Portuguese and the user searches for "historico" or "lingua"
- **THEN** the settings for "histórico" and "língua" are listed

## ADDED Requirements

### Requirement: The settings search answers to ordinary words
Every setting and every group of Connections SHALL have search words in each interface language, and the translation check SHALL fail when one lacks them. When no setting holds every word typed and no group of Connections matches, the search SHALL list the settings that hold the most of the words, under "Similar settings".

#### Scenario: A connection by its name in Portuguese
- **WHEN** the interface is in Portuguese and the user searches for "calendário" or "telemóvel"
- **THEN** the search offers Connections, at Apps or at Messengers

#### Scenario: A sentence
- **WHEN** the user searches for "quero mudar o tamanho das letras"
- **THEN** Readability is listed under "Similar settings"

#### Scenario: Nothing alike
- **WHEN** no setting holds any of the words in any form
- **THEN** the search says "Nothing found"

### Requirement: The current model says whether Private is on
Under "Current model", Settings SHALL say whether Private is on or off and SHALL open the Private switch from there. It SHALL NOT show the name of the switch alone under a service that runs outside this computer.

#### Scenario: A service outside this computer
- **WHEN** the current model runs on an outside service and Private is off
- **THEN** the card names the model and the service and says "Private is off"
