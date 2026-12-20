## Why

R3.13 (Código, ACP report, following report 08 §7 f6). The task client loses persistent approvals, drops plans and diffs and stops when the agent needs sign-in.

## What Changes

- Discover seven current ACP launchers with brand-safe names.
- Offer agent sign-in on demand, show plans and diffs and remember approved actions in the chat.

## Capabilities

### Modified Capabilities

- `code/external-agents`: task interactions over ACP v1.

## Impact

Shared Rust driver, external turns, translated settings and live checks on Linux, macOS and Windows.

## Out of scope

Installing agents, collecting credentials, changing the process environment or exposing Cortex files and terminals.
