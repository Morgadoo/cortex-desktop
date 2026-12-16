# Spec Delta: settings/levels

## MODIFIED Requirements

### Requirement: The search finds settings at every level
The settings search SHALL find advanced settings whatever the switch, SHALL match a setting's label and keywords both in English and in the interface language, SHALL mark a hit as advanced while the switch is off, and choosing an advanced hit SHALL open it with its section's advanced settings shown, without turning the switch on.

#### Scenario: Searching for an advanced setting in Basic
- **WHEN** the switch is off and the user searches for "vault"
- **THEN** Vault is listed, marked "Advanced", and choosing it opens Agents and automation at the Vault card, offering "Always show advanced options", with the switch still off

#### Scenario: Searching for the switch
- **WHEN** the user searches for "advanced"
- **THEN** "Show advanced options" is listed, and choosing it highlights the switch at the foot of the navigation

#### Scenario: Searching in the interface language
- **WHEN** the interface is in Portuguese and the user searches for "programador"
- **THEN** "Sou programador" is listed, marked "Advanced"
