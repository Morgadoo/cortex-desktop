# agents/run-budget Specification

## Purpose

Account for model costs and enforce the monthly spending limit on agent runs.

## Requirements

### Requirement: A gateway model is priced by its maker's price
When neither the provider nor the catalog prices a model call under its own vendor, the app SHALL price it, in this order, at the price the person entered for that model (an advanced setting, in US dollars per million input and output tokens), at the catalog's price of the same base model id at its maker, or at nothing for a model on this computer. The price found SHALL count in the conversation's cost, the run's trace and the agent's spend alike.

#### Scenario: A Claude model through an OpenAI-compatible gateway
- **WHEN** an agent runs on `openai/claude-sonnet-5-5` through a gateway that reports no cost
- **THEN** each call is priced at the catalog's price of `anthropic/claude-sonnet-5-5`, and the agent page shows a cost in dollars, not "Custo desconhecido"

#### Scenario: The person's own price
- **WHEN** the person entered a price for a model in the advanced setting
- **THEN** that price is used for the model's calls, before the catalog's

### Requirement: An unknown price is counted at a conservative estimate
A call to a model elsewhere with no price at all SHALL be counted, for budgets, at $15 per million input tokens and $75 per million output tokens, kept apart from the known cost. Wherever the spend is shown, it SHALL be marked as an estimate, with a line saying the model's price is unknown and where to set it.

#### Scenario: A model nobody prices
- **WHEN** an agent runs on a cloud model the catalog does not list under any maker
- **THEN** its page shows "≈ $X (estimativa)" and the note, and its budget counts the estimate

### Requirement: An agent's run stops at its monthly budget
An agent's turn SHALL be given a cost cap of what is left of its monthly budget when the turn starts, counting known and estimated costs. When the turn reaches it, the next step SHALL be its last, without tools, and SHALL say that the agent's monthly budget is used up; the next turn SHALL be refused until the budget is raised or the month changes.

#### Scenario: A run reaches the cap
- **WHEN** an agent with $1 left of its budget keeps calling tools and its priced calls add up past $1
- **THEN** the run's next step answers without tools, and a new message to the agent is refused with the budget's sentence

### Requirement: The monthly stop preserves the turn's allowance
The saved monthly stop SHALL state the amount available to the turn when it started and the amount spent by that turn, marking estimates as such. It SHALL distinguish that allowance from the full monthly budget. Reopening the conversation SHALL preserve this explanation, link to the agent budget and offer no Continue action for the exhausted allowance.

#### Scenario: An estimated call crosses the remaining allowance
- **WHEN** a turn starts with USD 1.00 left of a USD 10.00 monthly budget and spends an estimated USD 1.50
- **THEN** the notice identifies the monthly stop, USD 1.00 available at the start and USD 1.50 spent as an estimate, with no further paid call

#### Scenario: A later change does not rewrite the past
- **WHEN** the person raises the monthly budget or a new month starts and the conversation is reopened
- **THEN** the saved explanation still shows the original amounts, and a new message is checked against the current allowance
