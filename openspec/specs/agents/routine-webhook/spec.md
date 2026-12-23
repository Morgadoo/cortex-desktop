# agents/routine-webhook Specification

## Purpose

Say what a routine's webhook may send, so that only the answer of a verified run leaves the computer, once, to the chosen address.

## Requirements

### Requirement: A webhook gets the answer of a verified run only
When a routine with a webhook finishes, the app SHALL post its final answer only if the run was verified, the saved chat still ends with that exact turn, the routine recorded that same run as its latest and, when an agent ran it, the run's results were published and read back. The post SHALL NOT include the prompt, earlier messages, tool calls, tool results or reasoning.

#### Scenario: A verified run
- **WHEN** a routine with a webhook finishes with an answer and its results are published
- **THEN** the webhook receives one POST with the routine, its status and that answer

#### Scenario: The chat moved on
- **WHEN** another message, an edit or a second run changed the chat before the notice was sent
- **THEN** no answer from that chat is posted

#### Scenario: A result could not be published
- **WHEN** an agent's run could not keep one of the files it was to keep
- **THEN** the notice carries no answer

### Requirement: Other runs send only how they ended
A run that failed, was stopped at a limit, cancelled or not verified, or in which the model was kept from confidential content, SHALL send at most its routine, chat id, status and time, with an empty answer and no error text. The fields chat apps show SHALL say how the run ended in the interface language.

#### Scenario: A limit stop
- **WHEN** a cost, step or time limit stops the run after it wrote some text
- **THEN** the notice carries no part of that text

#### Scenario: A failure
- **WHEN** the model service returns an error
- **THEN** the notice says the routine could not finish, without the error

### Requirement: Private or doubtful runs send nothing
The app SHALL make no request when the chat is temporary or confidential, when any model of the turn read confidential or restricted content, when the results take such a classification, or when the chat, routine, agent, address, results or settings cannot be confirmed as the run's own.

#### Scenario: A confidential read
- **WHEN** a routine on a local model reads a restricted document, even if the run then fails
- **THEN** its webhook receives nothing

#### Scenario: The person edits the routine during the run
- **WHEN** the webhook is removed or changed while the routine runs
- **THEN** neither the old nor the new address receives a notice of that run

### Requirement: A notice is one request to the chosen address
The app SHALL send each notice once, SHALL NOT follow redirects, and SHALL NOT write the address or the network error to its log. With Privado on it SHALL send only to an address on this computer, without a proxy.

#### Scenario: A redirect
- **WHEN** the webhook answers with a 307 or 308 redirect to another address
- **THEN** the other address receives nothing
