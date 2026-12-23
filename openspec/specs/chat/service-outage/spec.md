# chat/service-outage Specification

## Purpose

Keep work that is already done when the model's service goes away for a while, without spending anything or acting on its own.

## Requirements

### Requirement: Work done waits for the service
When a turn that has run a tool cannot reach its model's service, or the service is busy or failing, Cortex SHALL keep making the same call at growing intervals of at most five minutes, until it is answered, the person stops it, or the limit in the settings has passed. The turn SHALL then go on from where it was.

#### Scenario: The service returns after twenty minutes
- **WHEN** the service stops answering after a step of the turn and answers again twenty minutes later
- **THEN** the turn finishes, and no step runs twice

#### Scenario: The limit passes
- **WHEN** the service does not answer within the limit
- **THEN** the reply fails with its reason, and Continue picks up from the work done

### Requirement: The wait a service asks for is waited
When a refusal carries `Retry-After`, in seconds or as a date, the next call SHALL NOT be made sooner, up to 60 seconds for a quick attempt and five minutes in the long wait, and the waiting line SHALL count to that moment. An errand outside a turn SHALL NOT call again a model that asks for more than 30 seconds.

#### Scenario: A busy service asks for forty seconds
- **WHEN** a service refuses a call with `Retry-After: 40`
- **THEN** the line counts from forty seconds, and the call is made then

### Requirement: Only reaching the service has a time limit
A model call SHALL be given up when the connection, TLS included, is not made within 12 seconds. A reply that is slow to come, from a model that is thinking or a local server loading one, SHALL NOT be cut by that limit.

#### Scenario: A model that takes its time
- **WHEN** the service is reached and answers a minute later
- **THEN** the answer is used

### Requirement: A reply that breaks off is not paid for again and again
A call that fails after its reply had begun (text, thinking or a tool call) SHALL be started again at most twice in one step, whatever the model, counted apart from calls nobody answered, and SHALL NOT start a long wait. After that the reply SHALL fail with Continue and "Use another model", and its details SHALL say how many times the connection broke off.

#### Scenario: Every reply breaks off
- **WHEN** a turn with work done gets a reply that breaks off, three times in one step
- **THEN** no fourth call is made, and the card's details say that the connection broke off 3 times

#### Scenario: It breaks off once and then nobody answers
- **WHEN** a reply breaks off and the calls after it get no answer
- **THEN** the turn waits for the service as for any other outage

#### Scenario: A backup model is set
- **WHEN** the reply breaks off for the second time
- **THEN** the second and last new start goes to the backup model

### Requirement: A reply that broke off counts as spent
Cortex SHALL add the cost of a call that broke off to the chat's total, estimated from the size of the request and of what had arrived, and SHALL mark it as an estimate. Every cost limit SHALL count it, and no new start SHALL be made once a limit that ends the turn is reached.

#### Scenario: The limit is reached by a reply that broke off
- **WHEN** a turn has a cost limit that ends it, and a reply that breaks off reaches the limit
- **THEN** the call is not made again, and the turn ends saying that its budget ran out

#### Scenario: The price is known
- **WHEN** a reply from a model with a known price breaks off
- **THEN** the chat still shows its cost, marked with "≈"

### Requirement: What does not wait
A turn with no work done SHALL fail after its few quick attempts. A refused key, an account out of credit, and a model, region or request that is not allowed SHALL NOT be waited for. With "Do not keep trying" chosen, nothing SHALL be.

#### Scenario: A first question
- **WHEN** the service does not answer the first call of a new question
- **THEN** the reply fails within seconds

#### Scenario: Out of credit in the middle of the work
- **WHEN** the service answers after several steps that the account is out of credit
- **THEN** there is no long wait

### Requirement: The backup model comes first
When a backup model is set, it SHALL take over before any long wait.

#### Scenario: A backup is set
- **WHEN** the service of the chosen model goes away and the backup model answers
- **THEN** the turn goes on with the backup model without a long wait

### Requirement: The wait is explained and in the person's hands
While it waits, the chat SHALL say since when the service has been away and when the next try comes, and SHALL offer "Try now" and "Stop". Words of a call that broke off SHALL be taken back before the next one.

#### Scenario: Try now
- **WHEN** the person presses "Try now"
- **THEN** the call is made at once, once

#### Scenario: Stop
- **WHEN** the person presses "Stop"
- **THEN** the turn ends at once with its work kept, and no call is made

### Requirement: Waiting is not working time
The wait SHALL NOT count towards the turn's own time limit and SHALL send nothing but the retry. A time limit given to a headless run SHALL still hold: the wait ends before it.

#### Scenario: A turn with a time limit
- **WHEN** a turn limited to 30 minutes works for 10, waits for 40 and is answered
- **THEN** it still has 20 minutes

### Requirement: Sleep and closing do not lose the work
Once a sleeping computer wakes, the next try SHALL be made within seconds if its moment has passed, and time asleep SHALL NOT count towards the limit. When Cortex closes during a wait, the chat SHALL offer to continue once opened again and SHALL NOT start by itself.

#### Scenario: Cortex closes during the wait
- **WHEN** Cortex closes while a turn waits and is opened again
- **THEN** the finished steps are in the chat with a Continue button, and no call has been made

### Requirement: Sub-agents and unattended runs
A sub-agent SHALL wait from its first call, as part of the work of the turn that started it, and Stop and "Try now" in the chat SHALL reach it. A routine SHALL wait only once it has work done, and SHALL report after the wait.

#### Scenario: A sub-agent waits
- **WHEN** the service goes away while a sub-agent works
- **THEN** its row says so, and the turn gets its report once the service returns
