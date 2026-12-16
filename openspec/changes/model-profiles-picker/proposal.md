# Proposal: model-profiles-picker

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.4. Report 04 M1 and §4 ("Seletor de modelo: de lista a intenção"), report 05 §7.1, and the canonical vision §3: the composer's model picker today lists every model of every provider, by technical name, with a separate thinking-level control. Someone new does not know whether to pick `claude-sonnet-5-5`, `gpt-5.5-mini` or `qwen3.8`. The canonical vision fixes the answer: the picker offers three **model profiles**, **Rápido · Equilibrado · Inteligente**, plus a **"Privado (no computador)"** switch that moves all three to models on this computer; "Ver todos os modelos" stays for advanced users.

R2.9 (welcome wizard) and R5.4 (hardware profiles) build on the profiles, so they must exist first (04 §6.4).

## What Changes

- **Three profiles as model references.** `profile/fast`, `profile/balanced`, `profile/smart` are model references like `auto/router`: the composer, agents, the default model and the app's own errands can use them. The backend resolves a profile to a real model **for every turn and every errand**, so changing profile changes the model actually used.
- **A profile → model map per cloud provider**, with automatic defaults chosen from the provider's models by name (Haiku/mini/flash → Rápido; Sonnet/medium or an unmarked model → Equilibrado; Opus/pro/large → Inteligente), newest first. A provider without a model for a tier falls back to its nearest tier, so every profile works with any provider that has at least one model. When the user listed extra model ids for a provider (an OpenAI-compatible gateway whose models are not in the catalogue), the defaults are chosen among those ids.
- **The "Privado (no computador)" switch**: when on, the three profiles resolve to models on this computer (Ollama, llama.cpp-compatible servers, built-in models), smallest to largest by parameter count, and never to a cloud model. When no local model is available, the turn stops with a message saying how to set one up.
- **A thinking level implied by the profile**: Rápido answers without extended reasoning, Equilibrado reasons a little, Inteligente reasons for complex tasks (only where the model can reason). The separate thinking-level control is shown only for a model picked from the full list.
- **The picker**: three profile rows (name, promise, and in small print the model each one uses), the Privado switch, and "Ver todos os modelos" only when "Mostrar opções avançadas" is on, which opens the existing full list with its search.
- **Advanced settings (Settings → Providers & models, only with advanced options on)**: a "Model profiles" card to choose which cloud provider the profiles use and, per provider and for Privado, which model each profile uses, typed freely so a gateway's own ids work.
- New installs start on Equilibrado.

## Capabilities

### New Capabilities

- `models/profiles`: the three model profiles, the Privado switch, how a profile resolves to a model, and how the picker offers them.

### Modified Capabilities

None.

## Impact

- New `src-tauri/src/chat/models/profiles.rs` (layer 1, `models/`): profile enum, settings, resolution.
- `chat/models/providers.rs` (`ProvidersFile.profiles`, profile entries in the model list), `chat/models/connect.rs` (errands resolve profiles), `chat/turn/engine/routing.rs` and one line in `chat/turn/engine.rs` (turns resolve profiles), `chat/commands/providers_commands.rs` (two commands, default model).
- Webview: `chat/composer/pickers.ts`, `chat/composer/composer.ts` (thinking control), `core/models.ts` (profile helpers), `core/api.ts`, `settings/providers.ts` (advanced card), generated IPC types and command list, `styles/app/chat/composer.css`, translations in five languages.
- All three desktop platforms alike; nothing platform-specific.

## Out of scope

- "Ver todos os modelos" cleanup: duplicates, dated versions, readable names, active at the top (R2.5 `all-models-list`).
- Hardware-based local profiles, the bundled `llama-server` and the `mmproj` vision model (R5.1, R5.3, R5.4); the Privado map here uses whatever local models are already set up.
- "Escolher por mim" with the Decisor (R5); the existing Auto router stays as it is, in the full list.
- The "Pensar com mais tempo" switch inside Inteligente, prices and the cost column, filters and favourites in the full list (04 §4.2), and a project or agent showing an inherited profile.
- The welcome wizard's profile step (R2.9).
- Migrating stored settings: an existing default model stays as it is; no users before the first release.
