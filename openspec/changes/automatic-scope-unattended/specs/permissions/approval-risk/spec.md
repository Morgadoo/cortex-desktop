## MODIFIED Requirements

### Requirement: The user can make sending and paying always ask
Sending messages and paying SHALL ask every time in every approval mode in which someone is watching, whatever the Decisor says. An unwatched run SHALL NOT pay without the person's yes on its card, and SHALL send by itself only with "Send messages and act on websites" on, not with "Allow changes" alone. An advanced setting, off by default, SHALL make every such run need a yes to send, whatever its own switch says. Where no card can be answered, the call SHALL be refused.

#### Scenario: Off by default
- **WHEN** the setting is off and a scheduled run with "Send messages and act on websites" on sends an email, having read nothing from outside
- **THEN** it is sent without asking

#### Scenario: Someone is watching
- **WHEN** the setting is off and the model sends an email in Automatic
- **THEN** a card asks first

#### Scenario: On
- **WHEN** the setting is on and the model sends an email in Automatic, or a scheduled run whose own switch is on tries to
- **THEN** a card asks first in both, and a scheduled run that may not pause does not send
- **AND** the routine's switch is shown as off, with that reason
