## ADDED Requirements

### Requirement: Domains blocked together are asked about together
The domains a machine was refused since the agent's previous action SHALL be put to the person on one card that names each of them and offers "Permitir estes N sites" (for this run), "Permitir sempre" and "Recusar", each applied to all of them. One domain SHALL keep the single-domain card.

#### Scenario: Several sites at once
- **WHEN** one page load of the agent is refused three domains
- **THEN** one card names the three, and "Permitir estes 3 sites" lets all three through until the machine stops

### Requirement: A run with nobody to answer skips a blocked site
A run with nobody to answer SHALL never wait on a domain card by default: the domain SHALL stay refused for the rest of the run, the agent SHALL be told it was skipped, the run's report SHALL list it under the sites it did not open, and one notification at the run's end SHALL ask the person to allow the skipped sites from the agent's page. An advanced per-agent switch SHALL instead let a run whose schedule pauses for approval wait on the card.

#### Scenario: A scheduled run meets an unknown site
- **WHEN** a scheduled run of an agent is refused a domain
- **THEN** no card waits, the run goes on, and its report lists the domain

#### Scenario: Waiting is chosen
- **WHEN** the agent's switch is on and its schedule pauses for approval
- **THEN** the run waits on the card as a chat does

### Requirement: The page allows every recently blocked domain at once
When the agent's Machine section lists more than one recently blocked domain, it SHALL offer "Permitir todos", which adds each of them to the agent's list.

#### Scenario: After a run that skipped sites
- **WHEN** a scheduled run skipped two sites and the person presses "Permitir todos" on the agent's page
- **THEN** both are on the list and no longer shown as blocked
