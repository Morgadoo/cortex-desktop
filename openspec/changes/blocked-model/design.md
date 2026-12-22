## Context

`provider_error` (cortex-kernel) already turns a service's answer into one sentence. The card shows it and Continue resumes the stored conversation with whatever model it is sent. The model picker (`chat/composer/pickers.ts`) lists profiles, and the full list only with advanced options.

## Decisions

- **Which failures.** The frontend decides from the app's own sentence, and from the "no answer" and "busy" kinds of `error-text.ts`. No new error code crosses the boundary.
- **Which model failed.** The error event carries `failed`: the models the turn called and gave up on (the chosen one, and the backup when it was tried). The engine records them in the turn's state (application layer); the page cannot tell them from a profile reference.
- **The picker.** The existing popover and menu rows, in a recovery mode: models by name with the service under each, because profiles are what failed. First the ones the person configured (what the profiles use, the default model, the models on this computer), then "More models" for the rest, open when the first list is empty. Models of the failed service come after those of other services. External agents are left out: they would not continue this conversation's work.
- **Privacy.** With Private on, a confidential chat, or profiles that cannot be read, only models on this computer are listed. The engine's gate stays the authority: it refuses or reroutes whatever the page sends.
- **Continuing.** `chat_send` with `resume` and the chosen model. The chat records it as its model; `defaultModel` is not written.
- **No retry when out of credit.** `Retries::worth_a_try` answers no when the kernel reads the error as out of credit, attended or not. The one extra try of background requests is skipped for the same reason.

## Risks / Trade-offs

- A service that calls a short rate limit "quota" without naming a window would not be retried. The card then offers Continue, so nothing is lost.
- An agent with its own model continues this reply with the chosen one; its next message uses the agent's model again.

## Approval and sandbox

No new command reads files, runs code or lets a model act. The resumed turn goes through the same approvals as Continue.
