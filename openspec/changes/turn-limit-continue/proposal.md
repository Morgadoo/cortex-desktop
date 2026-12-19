## Why

R13.4a, part one of R13.4 (Código): the 19 December dogfood run stopped at the turn cap but appeared complete. Cached reads and delegated work were missing from some charges.

## What Changes

- Count discounted cache reads and worker usage. The default cap stays USD 2: with correct pricing and one-click Continue, a low cap is the safer default for people paying for an API (plan review, 19/12).
- Explain forced stops and show Needs you, with Continue or the agent's monthly budget settings.

## Capabilities

### Modified Capabilities

- `code/tasks`: turn accounting, limits and recovery.

## Impact

Shared Rust engine and storage, task status, generated bindings and translated webview on Linux, macOS and Windows. No new network access.

## Out of scope

Other R13.4 work, catalog changes and real-time reservation of parallel workers' budgets.
