## Why

R7 Voice: the Voice section of “Integração automática da Mistral” describes how people with a Mistral chat connection can dictate and hear replies. Today the provider speech paths lack the Mistral protocols.

## What Changes

- Offer separate opt-ins under advanced Voice settings, with account model suggestions and selectable presets.
- Reuse the chat credential and enforce local defaults, Private and manual actions.
- Exclude onboarding, realtime sessions, wake-word changes, cloning and automatic sending.

## Capabilities

### New Capabilities

### Modified Capabilities

- `settings/speech-engines`: configure and use Mistral for recorded speech.
- `models/speech-output`: list presets and play Mistral speech safely.

## Impact

Shared Rust audio commands and multimedia code, Voice settings and five translations on Linux, macOS and Windows. Depends on provider inventory from discovery.
