# Design: automatic-default

- **D1. The names come from one table.** `settings/general.ts` reads the labels from `chat/composer/modes.ts` (`MODES`), so the two places cannot differ again. Both are in the interface layer.
- **D2. The words are what the policy does.** "Deleting for good" is what cannot be put back; "when it is not sure" covers unknown effects and missing isolation, whose card explains itself.
- **D3. Nothing new runs.** No command, file or permission is added. The stored values (`cortex.mode`, `cortex.chatApproval`) and their defaults are the same, so a saved choice is kept.
- **D4. Platforms.** The change is text and tests, the same on Linux, macOS and Windows; the journeys run on Linux.
