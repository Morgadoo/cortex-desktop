## Why

Roadmap row V1.4 (phase R12) asked for a walk by a person with no technical guidance. The walk
(change `v1-walkthrough`) found that the activity log, the only answer to "what was sent", is
written for whoever built the app, and that a routine run finished with "Continuar" stays marked as
failed. It also found three smaller things of the same kind.

## What Changes

1. The activity log reads in everyday words: one line per thing the person or a routine did, with
   who received it, what kind of data, and when. Identifiers, internal names and JSON Lines stay
   behind advanced options, where every entry is still shown.
2. A failed routine run finished with "Continuar" is finished, and its history says it failed first.
3. A compatible server is named by its address in the model lists and in the "Send to" button.
4. A document has export with a word on it, and Print.
5. Temporary chat says what it does where it is turned on.

## Capabilities

### New Capabilities
- `plain-activity`: what the log, a routine and a temporary chat tell a person.

### Modified Capabilities
None.

## Impact

Activity log dialog and the entries it records (new fields; no migration), task runs, model lists,
document panel. No new dependency and no new network destination.

Out of scope: rewriting the log's storage or chain, export formats, and anything recorded by an
agent's own programs that the app does not see.
