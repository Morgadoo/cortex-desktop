# Proposal

## Why

R2.9a extends the four-step welcome in report 04 §3.8 following the owner's 21 December test. People with a key for an OpenAI-compatible server cannot enter its address in step two today and could accidentally check that key with OpenAI instead.

## What Changes

- Add “OpenAI-compatible server” alongside OpenAI in the existing Service list. It must be visible without advanced settings because it determines the recipient of a credential. Only this selection reveals the address and model controls.
- Identify the destination before asking for a key, check against the entered server without a paid completion, then save the checked address, key and chosen models together in the existing provider slot.
- Keep local setup first, no choice preselected, all four steps, the skip action, and existing named providers. Protect a configured address and its models when reopening setup.
- Out of scope: new provider slots, anonymous gateways, changing the server's protocol, changing the credential store, automatic discovery on typing or migrating settings.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `onboarding/welcome`: support a user-supplied OpenAI-compatible destination and bind checks, model selection and saving to it.

## Impact

Welcome model and dialog, provider discovery and saving, five translations, first-run tests and owner documentation. Reuse the Settings provider, system keychain and network safeguards on Linux, macOS and Windows. No new dependency or service.
