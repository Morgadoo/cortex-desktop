## Why

R3.15 (owner request of 17 December, following report 08 §7 phase 6) closes an environment leak. External coding agents inherit unrelated application credentials even though task variables are withheld.

## What Changes

- Start CLI and ACP agents with an explicit OS environment and preserve their own sign-in.
- In Advanced, let the user grant or revoke access for one supported agent for this app session. Offer a matching saved key or the already running local chat model where supported.
- Refuse unavailable or mismatched grants and keep credentials out of configuration, arguments, diagnostics and the interface.

## Capabilities

### Modified Capabilities
- `code/external-agents`: isolated launch and explicit per-agent provider access.

## Impact

The Code home, external turn drivers and a desktop command change. Registry installation, autonomous execution, OS sandboxing (R6.14), new logins, custom command grants and model downloads are outside this package.
