## Why

R6 (Agentes), R6.20 in the implementation plan and section 7 of `docs/versao-pessoal-1.md`: changing an agent can make past runs appear to have used different settings. Asking for more results also loses the selected run.

## What Changes

Record the starting model, effort and place for an agent chat. Show recorded details only and let people reveal the rest of that chat's outputs in place with a keyboard or pointer.

## Capabilities

### New Capabilities

- `agents/run-outputs-bar`: historical details and results on each run row.

### Modified Capabilities

None.

## Impact

The turn engine, conversation store and index, generated window types and Agentes page change. Activity, gallery filters, routing and backfilling old chats are out of scope.
