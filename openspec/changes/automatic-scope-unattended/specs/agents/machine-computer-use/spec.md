## MODIFIED Requirements

### Requirement: Actions inside the agent's machine need fewer approvals
Input inside the agent's own machine SHALL run without a card, except in Plan, when the machine cannot reach the network or the person allowed acting on websites there; otherwise it SHALL ask. An action marked irreversible, stating that it pays, matching a risky pattern or stating no intent SHALL ask in every mode, or be refused where nobody can answer. So SHALL one stating that it sends, unless the run may send by itself. The Decisor and "ask first" SHALL still add a card.

#### Scenario: A click in Ask mode
- **WHEN** an agent whose machine has no network clicks a text field inside it in Ask mode with intent "click the name field"
- **THEN** the click runs without a card

#### Scenario: Submitting a form
- **WHEN** the action's intent is "submit the form" or "buy the ticket", or the action is marked irreversible whatever the language of its intent
- **THEN** it asks in every mode, and a scheduled run that may not pause refuses it

#### Scenario: Plan mode
- **WHEN** the turn is in Plan mode
- **THEN** any action other than a screenshot is refused, as on the host

#### Scenario: Intent that differs from the action
- **WHEN** the machine can reach a site, the chat has not allowed acting there, and a click states "open the menu"
- **THEN** a card asks before the click, and a scheduled run that may not act on websites pauses for it or refuses it

#### Scenario: Allowed for the chat
- **WHEN** the person allowed the agent to act on websites in this chat
- **THEN** ordinary clicks run without a card, and one whose intent says it pays still asks

#### Scenario: A routine that may send
- **WHEN** a routine with "Send messages and act on websites" on clicks "Send" in its agent's machine with the intent "send the message", having seen nothing but that machine's screen
- **THEN** the click runs, and one whose intent says that it pays, or that has none, asks or is left out

#### Scenario: Marked irreversible
- **WHEN** that routine's action is marked irreversible
- **THEN** it asks or is left out, whatever its intent says
