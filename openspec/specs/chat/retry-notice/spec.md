# chat/retry-notice Specification

## Purpose

Tell a person who waits for a reply that the model's service has a problem, what Cortex is doing about it and what they can do.

## Requirements

### Requirement: A retried model call is told where the wait shows
While a failed model call of a turn is made again, the live reply SHALL say in plain words what is wrong with the model's service, when the next attempt comes or that it is under way, which attempt it is and of how many, and that the person can wait or stop. The disclosure that shows the wait SHALL keep its focus and stay open or closed.

#### Scenario: The service cannot be reached
- **WHEN** the first call of a reply fails because nothing answers
- **THEN** the waiting line says that the model's service isn't answering, with a count to attempt 2 of 3, in place of "Thinking…"

#### Scenario: Leaving and coming back
- **WHEN** the person opens another chat, or reloads the window, and returns during a retry
- **THEN** the line shows the same attempt and its count has not started over

### Requirement: The reason is plain and specific
The notice SHALL use different words for a service that cannot be reached, one that is busy and one that failed. It SHALL NOT show an address, a status code or the provider's own error.

#### Scenario: A rate limit
- **WHEN** the service refuses a call because of a rate limit
- **THEN** the line says that the service is busy, not that it isn't answering

### Requirement: The notice ends with the retry
The notice SHALL disappear as soon as the service sends anything, the backup model takes over, or the turn ends. After the last failed attempt only the error card SHALL remain.

#### Scenario: Recovery
- **WHEN** a later attempt is answered
- **THEN** the line returns to normal before the first word, and nothing about the retry stays in the saved chat

### Requirement: Stop works during a retry
Stop SHALL end the turn at once while Cortex waits to try again and while an attempt has no answer yet, and no further call SHALL be made.

#### Scenario: Stopping during the wait
- **WHEN** the person presses Stop between two attempts
- **THEN** the reply ends without waiting for the next attempt, and the question stays in the chat

### Requirement: Work elsewhere says it too
A sub-agent's row SHALL say that its model call is being retried and then return to what it was doing. Activity and Today SHALL say what is wrong on the row of a run they list as working.

#### Scenario: A sub-agent waits
- **WHEN** a sub-agent's model call is made again
- **THEN** its row says so, and the chat's own line does not
