# Design: model-profiles-picker

## Context

See proposal.md for why. Current behaviour, `master` at `668f288`:

- `webview/pages/app/chat/composer/pickers.ts` `openModelPicker` lists `state.models` grouped by provider label, with a search box, "Compare models…" and "Manage providers". Picking a model sets `state.model` and saves it as the default (`chat_set_default_model`).
- `composer.ts` `renderBar` shows a thinking-level control (Fast · Think a little · Think · Think harder) next to the model button when the model can reason; `state.speed` goes with every `chat_send`.
- A model is a reference `vendor/model`. `chat/models/router.rs` already has one virtual reference, `auto/router`, resolved in `turn/engine/routing.rs` `auto_route` (turns) and in `models/connect.rs` `connect_model` (errands: titles, translations, rewrites). Its two models live in `ProvidersFile.router_fast/router_strong`.
- `providers::models(file)` lists the models of every ready provider: the catalogue's for cloud providers plus the ids the user typed (`custom_models`), and the live listing of local servers (Ollama, llama.cpp/LM Studio/vLLM). Built-in models (`local/…`) are added by `chat_list_models`.
- The owner's set-up: one OpenAI-compatible gateway configured as the `openai` provider with extra model ids (`claude-sonnet-5-5`, …) that the catalogue does not know.
- `prefs.showAdvanced` ("Mostrar opções avançadas") is the switch for advanced controls in the window.

## Goals / Non-Goals

**Goals:**
- Three profiles and a Privado switch in the picker; the full list only in advanced mode.
- The profile chosen decides the model of the turn, resolved in the backend, testable without a network.
- Works for any provider, including gateways whose ids are not in the catalogue; never leaves a profile without a model when the provider has one.

**Non-Goals:**
- Hardware detection, curated local catalogue, Decisor, prices (later packages; see proposal).

## Decisions

### D1. Profiles are model references resolved late

`profile/fast`, `profile/balanced`, `profile/smart` are model references, like `auto/router`. They appear in the model list as three `ModelView` entries (vendor `profile`), so `state.model`, the default model, agents' models and every select that lists models accept them without special cases. The backend resolves them:

- **Turns**: a new `profile_route` in `turn/engine/routing.rs`, called in `run_turn_on` right after `auto_route` (Auto may route to a profile), replaces `request.model` with the resolved reference before the turn starts. The conversation then records the model actually used, as it does for Auto.
- **Errands**: `connect_model` resolves a profile the same way, so titles, translations and rewrites follow the profile too.

*Rejected:* resolving in the window and sending the concrete model. The window would need the provider settings and local listings, and agents, scheduled tasks and Telegram turns (which send the stored default model) would bypass it.

### D2. One module, layer 1

New `src-tauri/src/chat/models/profiles.rs` (layer 1, `models/`), re-exported from `chat.rs` with the other `models` modules:

```rust
#[serde(rename_all = "lowercase")] #[ts(export)]
pub enum Profile { Fast, Balanced, Smart }          // "fast" | "balanced" | "smart"
pub const PREFIX: &str = "profile/";
impl Profile { pub fn reference(self) -> String; pub fn parse(reference: &str) -> Option<Profile>; }

#[serde(rename_all = "camelCase", default)] #[ts(export)]
pub struct ProfileModels { pub fast: Option<String>, pub balanced: Option<String>, pub smart: Option<String> }

#[serde(rename_all = "camelCase", default)] #[ts(export)]
pub struct ProfileSettings {
    pub private: bool,                              // "Privado (no computador)"
    pub provider: Option<String>,                   // cloud vendor the profiles use
    pub cloud: BTreeMap<String, ProfileModels>,     // per vendor: model ids the user chose
    pub local: ProfileModels,                       // full references (ollama/…, llamacpp/…, local/…)
}
```

It is stored in `ProvidersFile.profiles` (`chat/providers.json`), with the other model choices. No migration: an absent field reads as the default (cloud, automatic choices).

Pure functions do the choosing, so they are unit-tested without a network: `cloud_provider(file)`, `pick_cloud(profile, file, vendor, models)`, `pick_local(profile, settings, models)`, `classify(id)`. One async `resolve(config_dir, profile)` gathers the candidate models and calls them.

### D3. Which cloud provider

`profiles.provider` when it names a ready cloud provider; otherwise the vendor of the default model when that is a ready cloud provider; otherwise the first ready cloud provider in `PROVIDERS` order. When the user picks a profile and no provider is saved yet, `chat_set_default_model` saves the provider the previous default model belonged to, so moving from `anthropic/…` to Equilibrado stays on Anthropic.

### D4. Automatic choice within a provider

Candidates: the provider's ids the user typed (`custom_models`) when there are any (a gateway serves those; the catalogue may name models it does not have), otherwise the catalogue's chat models with tools.

`classify(id)` by words in the id, lower-cased:
- Rápido: `haiku`, `mini`, `nano`, `flash`, `lite`, `small`, `instant`, `fast`
- Inteligente: `opus`, `pro`, `large`, `ultra`, `reasoner`
- Equilibrado: `sonnet`, `medium`, and anything unmarked.

Within a tier the newest wins: version numbers in the id compared as a list (`claude-haiku-5-5` → [5,5]), larger first, then the shorter id. A model marked for the tier beats an unmarked one for Equilibrado.

Missing tier: Rápido → Equilibrado → Inteligente; Inteligente → Equilibrado → Rápido; Equilibrado → Inteligente → Rápido. So one model is enough for all three, and the gateway example (`claude-haiku-5-5`, `claude-sonnet-5-5`, `qwen3.8`) maps Rápido = Haiku, Equilibrado = Sonnet (the marked one beats the unmarked `qwen3.8`), Inteligente = Sonnet (no Opus listed).

A user's choice in `profiles.cloud[vendor]` wins and is used as typed, even when no listing has it.

### D5. Privado

With `private` on, a profile resolves only among local models: Ollama and llama.cpp-compatible servers the user set up (their own `/models` listing, as the full list does today) and downloaded built-in models. Automatic choice by parameter count read from the id (`qwen3.5:4b`, `gemma-4-26b-a4b` → 26): smallest = Rápido, largest = Inteligente, the middle one = Equilibrado (with two models, Equilibrado takes the larger); ids without a size sort after sized ones. A user's choice in `profiles.local` wins. With no local model the turn ends with: "There is no model on this computer for this profile yet. Set one up under Settings → Providers & models, or turn off Private." It never falls back to the cloud: Privado promises that nothing leaves the computer.

### D6. Thinking level implied by the profile

`profile_route` raises `request.speed` to at least the profile's level: Rápido `Fast`, Equilibrado `Low`, Inteligente `Think`. "At least", so an agent set to think keeps thinking on Rápido. The engine already sends a level only to models that can reason (`supports_reasoning`). The window hides its thinking control while a profile is chosen and resets `state.speed` to Fast when one is picked, so a leftover "Think harder" from a pinned model does not ride along.

### D7. The picker

`openModelPicker` asks `chat_model_profiles` (D8) and shows:

1. Three rows: label (Fast/Balanced/Smart, translated Rápido/Equilibrado/Inteligente), a one-line promise from 04 §4.2, and in small print the model it resolves to, or "Not available" in Privado without a local model. Balanced carries a "Recommended" tag. The chosen profile has a check.
2. A "Private (on this computer)" switch with "Nothing leaves this computer." Toggling saves the setting and re-renders the rows.
3. Only with `showAdvanced` on: "See all models ›", which swaps the menu body for the existing search and grouped list (profiles left out, they are above) with a "‹ Profiles" back button. A model picked there is pinned as before and the bar shows its name.
4. The footer stays: "Compare models…" and "Manage providers".

The bar's model button shows the profile's label when a profile is chosen. With advanced options on and a model pinned, the menu opens on the full list, where that model is.

*Changed while implementing:* the bar does not add " · Private": the window would have to ask for the profiles' settings on every model reload to know it; the picker shows the switch. The window's profile helpers live in a new pure module `core/profiles.ts` (unit-tested without the backend) rather than in `core/models.ts`.

### D8. Commands

- `chat_model_profiles() -> ProfilesView { settings: ProfileSettings, provider: Option<String>, cloud: Vec<ProfileChoice>, local: Vec<ProfileChoice> }`, where `ProfileChoice { profile, reference: Option<String>, name: Option<String> }` is what each profile resolves to in each mode (name from the model list when known, else the id).
- `chat_set_model_profiles(settings: ProfileSettings)`: saves; trims empty choices to `None`, refuses a `profile/…` or `auto/router` as a target (no loops).
Both are thin wrappers in `commands/providers_commands.rs`.

### D9. Advanced settings card

Settings → Providers & models gets a "Model profiles" card, built only when `showAdvanced` is on: a select of ready cloud providers (with "Automatic"), then for that provider three text inputs with a datalist of its models, placeholder = the automatic choice; then the same three for Privado with the local models. Saved on change. Free text is what makes a gateway's ids usable.

### Platforms, privacy and approval

Nothing platform-specific: Linux, macOS and Windows behave alike. No new network call: cloud resolution reads the catalogue and settings; Privado reads the listings of local servers the user configured, the same requests the model list already makes. The change runs no commands and gives a model no new ability, so there is nothing new to approve or sandbox; Privado narrows where a turn may go.

## Risks / Trade-offs

- **Name heuristics are guesses.** A provider naming a large model "mini" gets it in Rápido. Mitigation: the picker shows the model each profile uses, and advanced users can set it.
- **Privado lists local servers on every turn** (2 s timeout each when one is down). Acceptable for now; R5's bundled server will know its models without asking.
- **Profile entries appear in other model selects** (backup model, agents). They resolve there too (D1), which is useful (an agent on Equilibrado follows the map).
