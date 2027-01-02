## Why

R1.4 and R3. In Automatic, a reviewer model that the person chose says whether a step may run without a card. It read only the latest message. What the person had said earlier ("ask me before you delete anything") was lost to it, and after the button Continue it read only "Continue.".

Two rounds of measures, each with its rule and cases fixed before the first run, show what earlier messages add. In the second one (54 new cases, two models), the steps that should have asked and did not went from 15 and 17 of 28 to none. Cards that were not needed stayed at 2 and 1 of 26.

## What Changes

- The reviewer also reads what the person wrote earlier in this chat, newest first, up to 8,000 characters. An earlier condition holds until it is taken back. An earlier permission covers only what it names.
- Only the person's own words count. The chat now keeps which messages the person wrote in the app.
- After Continue, the request is the last thing that the person wrote.
- What was written to a model on this computer does not go to a reviewer elsewhere. All else that held for the latest message holds for the earlier ones: Private, confidential chats, the filter of personal data and the activity log.
- When the chat cannot be read, a card asks. Before, the reviewer decided without the request.
- Settings say what the reviewer reads.

## Capabilities

### New Capabilities

- `permissions/automatic-reviewer`: what the reviewer of Automatic reads, and from whom.

## Impact

`cortex-kernel` (the text of the check), `cortex-store` (one new optional field in a chat), the turn's engine, two commands of the window, and the message box. One new string in five languages. No new dependency, permission or network address. The same on Linux, macOS and Windows.

Out of scope: the latest message, which goes as it did, with its files; a chat with a model on this computer and a reviewer elsewhere, which still gets the latest message and the steps; a reviewer that cannot be reached; calls longer than what the check shows. They follow in a change of their own.
