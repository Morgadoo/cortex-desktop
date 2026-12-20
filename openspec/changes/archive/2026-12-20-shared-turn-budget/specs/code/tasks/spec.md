## ADDED Requirements

### Requirement: Delegated workers share the turn's remaining budget
The workers of a code turn's `delegate` call SHALL draw on what the parent turn has left in money and time, not on caps of their own. Each worker call SHALL add to the parent's visible total when it completes. Once the shared money is spent, no worker or parent model call SHALL start, so a turn exceeds its cap by at most the calls already in flight, one per worker.

#### Scenario: Two parallel workers cross the cap
- **WHEN** two workers with fixed prices together spend what the parent had left
- **THEN** both workers and the parent stop without another model call, and the turn records a cost stop

### Requirement: A money stop needs no paid answer and states the real spend
When a turn's money is gone, it SHALL end with a fixed translated answer and the limit notice without calling the model. The cost notice SHALL state the actual spend when it exceeds the cap. A time or step stop with money left SHALL keep its summary step.

#### Scenario: Overshoot is shown
- **WHEN** a turn with a USD 1.00 cap has spent USD 1.50 at its stop
- **THEN** the notice reads that the cap was reached and USD 1.50 was spent, and Continue is offered

### Requirement: A turn warns at 80% of its cost cap
A code turn SHALL add one translated notice the first time its spend reaches 80% of its cost cap while below the cap.

#### Scenario: Passing 80% once
- **WHEN** a turn's spend passes 80% of its cap and keeps working below the cap
- **THEN** exactly one warning notice appears in the conversation
