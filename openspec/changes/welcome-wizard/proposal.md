# Proposal: welcome-wizard

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.9. Report 04 §6.2 M4 ("Assistente de boas-vindas (4 passos)") and §3.8 ("Boas-vindas na primeira utilização"); the canon (VISAO-CANONICA §1) fixes "Boas-vindas: assistente de 4 passos no primeiro arranque" and says the Código entry appears when the person says "sou programador" in the welcome.

Today a fresh installation opens on an empty home screen and, when no model is available, throws the user straight into Settings → Providers & models: fifteen provider cards, base URLs, extra model ids, a backup model, a reviewer model. Nothing says which service to pick, a pasted key is only checked when the user thinks of pressing "Test" (which spends tokens), and nothing asks the person's name or language.

## What Changes

- **A four-step welcome** shown over the app on a fresh profile (no provider set up and the welcome never finished or skipped):
  1. **Where you work**: personal, work or study. Stored; it only changes the home screen's suggestions.
  2. **Connect a service**: pick a cloud provider, paste the key, "Check and continue". The key is checked with a real, token-free call (the provider's credential check, a model listing for most) before it is saved; a refused key, an unreachable service or another failure each gets a clear message and the "Where do I get a key?" link. Or choose **On this computer** (the built-in models' download list), or skip.
  3. **Your profile**: name and interface language. Changing the language reloads the window in it and the welcome resumes at this step.
  4. **Almost ready**: a "Sou programador" switch (stored, for R2.7 to show Código) and "Start your first chat".
- Every step can be skipped; "Skip setup" ends it at once. Back and Escape go one step back (Escape on the first step closes it, like "Skip setup"). It is keyboard navigable (choices are radio groups, focus moves to each step's first control, Enter submits the key).
- Once finished or skipped it does not come back by itself. **Settings → Providers & models** has "Set up again" behind "Mostrar opções avançadas".
- Backend: a command `chat_check_provider_key` that runs rig's credential check for a vendor with a key that is not saved, and a `checksKey` field on each provider view so the welcome offers only the providers it can check.

## Capabilities

### New Capabilities

- `onboarding/welcome`: when the welcome shows, its four steps, skipping and going back, what it stores, the key check, and how to open it again.

### Modified Capabilities

None.

## Impact

- New `webview/pages/app/core/welcome.ts` (pure step model, show condition, connect flow; preferences) and `core/welcome.test.ts`.
- New `webview/pages/app/pages/welcome.ts` (the dialog) and `webview/styles/app/pages/welcome.css`.
- `webview/pages/app/shell/main.ts` (open it at startup instead of Settings → Providers when it applies), `settings/providers.ts` ("Set up again", advanced), `chat/home-view.ts` (one suggestion per place), `core/prefs.ts` (the shared "programmer" preference), `core/api.ts`.
- `src-tauri/src/chat/models/key_check.rs` (new, layer `chat/models`), `chat/models/providers.rs` (`checks_key`), `chat/commands/providers_commands.rs` (thin command); generated `handlers.rs`, `commands.ts`, `ipc.ts`, permissions.
- Strings in five languages. Same on Linux, macOS and Windows (no platform code; the keychain is used only after the key passed the check, as Settings already does).
- Network: the key check calls only the provider the user picked, with the key the user pasted, when the user presses the button.

## Out of scope

- Choosing a default profile (Rápido · Equilibrado · Inteligente) as a wizard step (§3.8 "Como preferes que responda?"): R2.4 already starts every new installation on Equilibrado and maps the profiles automatically; the task fixes step 3 as name and language.
- The §3.8 "Na nuvem / Os dois / Só no computador" question as step 1: the roadmap package defines step 1 as where the person works (personal, work, study); the cloud/local choice is inside step 2.
- A local model download started in the background for "Os dois", folder access, email/calendar and theme in step 4.
- Showing the Código entry from the "programmer" switch: R2.7 (`code-entry-visibility`) reads the stored value.
- Base URL and "Servidor próprio (Ollama, llama.cpp, LM Studio)" inside the welcome: they stay in Settings → Providers, which the local step points to.
- Providers whose key cannot be checked without spending tokens (Perplexity, and any without a credential check in rig): set up in Settings.
- Migrations: the new preferences are new keys.
