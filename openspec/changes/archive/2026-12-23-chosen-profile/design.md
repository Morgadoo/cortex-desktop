## Context

`run_turn_on` replaces the request's model in three steps (`auto_route`, `profile_route`, `classification_route`) and `prepare_conversation` stores the result as the chat's `model`. Ratings, spending, the project's cards, exports and the runs list read that field as "the model that answered". The composer reads the same field as "the model the person chose".

## Decisions

### D1. A second field, only when the two differ

`Conversation.chosen_model` holds the profile or Automático the person sent the message with, when the engine turned it into another model. `model` keeps its meaning, so its readers do not change. The composer uses `chosen_model` when it is there.

Alternative considered: storing the profile in `model` and the answer's model only in the turn's notes. Rejected: five readers would need the note, and older notes do not have it.

### D2. The latest choice wins

Every turn sets or clears the field, and picking a model in the composer sets it the same way. A reply asked again with another model keeps that model as the chat's choice, as today.

### D3. "Adaptive"

The other choices are adjectives that say how the answer comes: Fast, Balanced, Smart. "Adaptive" says that it changes with the message, and it is one word, so it fits the button. The reference `auto/router`, the log and the specs keep their names.

The field is in the store, the choice is recorded in the turn engine and read in the page's `chat/composer`. No approval or sandbox rule changes.

## Risks / Trade-offs

Chats answered before this change have no recorded choice and show their model, as today.
