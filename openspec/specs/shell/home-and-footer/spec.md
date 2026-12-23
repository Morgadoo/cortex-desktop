# shell/home-and-footer Specification

## Purpose

Defines what the sidebar's footer shows, the home screen when no model is configured, and the home screen's suggestions.

## Requirements

### Requirement: The footer shows the user's name and the month's spend
The sidebar footer SHALL show the user's name ("You" when none is set) and, under it, this month's spend summed from the chats updated this month, as "$X.XX this month" in English and in the language's own form in the others. It SHALL leave the spend line out when that sum is zero or unknown, and SHALL NOT show a provider's or a model group's name.

#### Scenario: Fresh profile
- **WHEN** a new profile with no chats opens the app
- **THEN** the footer shows the name and no spend line, and no "Agent programs" or "Profiles"

#### Scenario: Spend this month
- **WHEN** chats updated this month cost $0.42 in all
- **THEN** the footer shows "$0.42 this month" under the name, and "0,42 $ este mês" in Portuguese

#### Scenario: Only last month
- **WHEN** every chat with a cost was last updated in an earlier month
- **THEN** the footer shows no spend line

### Requirement: The home screen without models offers set-up
When no model is available, the home screen SHALL show, in place of the message box and suggestions, a panel "Choose a service to start" with a "Set up a model" button that opens the welcome at its service step and a link to Settings → Model. Once a model is available, the home screen SHALL show the message box again.

#### Scenario: No models
- **WHEN** the app opens with no model configured and the welcome closed
- **THEN** the home screen shows "Choose a service to start", "Set up a model" and the link to Settings → Model, and no message box

#### Scenario: Setting up
- **WHEN** the user presses "Set up a model" and connects a service in the welcome
- **THEN** the welcome's service step opened, and after it the home screen shows the message box

### Requirement: The home screen shows four everyday suggestions
The home screen of a plain new chat SHALL show exactly four suggestions of everyday tasks and no "Discover more" while the profile has made nothing yet (no chat, project, agent or scheduled task), in Hoje's "Get started" section. When the welcome's place is known, its suggestion SHALL be the first of the four. Once the person has made something, the suggestions SHALL give way to the Hoje sections.

#### Scenario: No place
- **WHEN** the welcome's first step was skipped and the profile is new
- **THEN** the home screen shows four suggestions

#### Scenario: A place
- **WHEN** the user chose Work in the welcome and the profile is new
- **THEN** the first of the four suggestions is the one about an email to the team, and it is not repeated

#### Scenario: After the first chat
- **WHEN** the person has at least one chat
- **THEN** the home screen shows the Hoje sections and not the four suggestions
