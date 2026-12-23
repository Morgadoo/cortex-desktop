# Errors with details

## Why

When an action in Code failed, the person got one of two things. Either Git's or `gh`'s own words as the whole message, in a notice that left after six seconds, or the app's sentence with those words thrown away. A person who does not know Git could act on neither.

Roadmap phase: R8 (interface quality).

## What Changes

- One form for a failed action: the app's translated sentence says what did not happen and what to do, and the program's words stay under Details, with Copy.
- It is the chat's `error-card`. It sits where the action has a place on the screen, and otherwise in a dialog that stays until it is closed.
- **Contract:** an error that carries a program's words marks where they begin with a line `[said:<program>]`. What comes before the mark is the app's own advice. An error without the mark is the app's own refusal and is shown as written.
- The mark is between the backend and the window only. Logs, records and tool results for a model carry the words without it.

## Out of scope

Errors outside Code (connections, models, files). The command tool's notice and the terminal run, which have no window of their own for this.
