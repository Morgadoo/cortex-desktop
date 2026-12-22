# Design

## Context

The engine releases a chat before the scheduled run reads it back, so "the last message of the chat" can belong to another turn. The confidential flag of a chat is saved with it, and a failed save can lose it.

## Decisions

**Follow the turn, not the chat.** The scheduled run (turn layer, `turn/engine/scheduled.rs`) opens a task-local capture around its turn. The engine adds every gate it creates (the turn's, its workers' and the one after a switch to the backup model), the time of the prompt, and the chat as the turn left it. An `after_answer` hook that rewrites the answer updates that last copy; a hook that refuses it does not. A turn with no webhook has no capture and pays nothing. Passing the capture as an argument was rejected: it would cross the host, the recorder and every turn that is not a routine.

**Three outcomes.** Nothing, state only, or the answer. A confidential read recorded by any gate gives nothing, even if the chat's flag was not saved. A gate that withheld something gives the state only, since the answer may repeat the title. The answer needs the saved chat to equal the captured one.

**Reuse the recorded identity.** For an agent, `run_results` returns what it published and reads it back with the exact run lookup of R6.20a. Unreadable manifests, a second report and any classification that stays here give nothing. A file that could not be kept gives the state only. The routine's own record must hold the same run as its latest, at the same address. The limit comes from R13.4a's finish and saved stop.

**Fail closed on settings.** The privacy and provider settings are read with the loader that reports damage, not the one that falls back to defaults.

**One request.** The clients without redirects from `support/http.rs`; the loopback one ignores the system proxy. The log says the HTTP status or that the request failed, never the address, which can hold a secret.

**A readable notice.** Slack and Discord show only `text` and `content`, so a notice without an answer says how the run ended with the sentences the desktop notification already uses.

## Risks

- A routine whose chat gets a new message in the moments between its end and its notice sends the state instead of the answer. That is the safe side.
- Text the user pasted, or that a program or connector returned, has no classification: it counts as an ordinary answer, as everywhere else in R5.10.

No command is run, no file outside the app's store is read, and approvals and sandboxing do not change.
