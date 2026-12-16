# Design: welcome-wizard

## Context

See proposal.md for why. Current behaviour, `master` at `c928f1e`:

- `webview/pages/app/shell/main.ts` `start()` loads the lists, then `if (!state.models.length) void openSettings('providers')`.
- `settings/providers.ts` `providerCard` saves a key with `api.saveProvider` (`chat_save_provider` writes it to the OS keychain and marks the provider `hasKey`), and "Test" sends a 16-token completion (`chat_test_model`) to a model of a provider that is already saved.
- rig 0.46 has a token-free credential check per client: `OpenAI::verify()` (per OpenAI-shaped dialect, `quirks.verify_path`: `/models` for OpenAI, Mistral, Groq; `/user/balance` for DeepSeek; `/key` for OpenRouter; `/v1/api-key` for xAI; empty for Perplexity), `Anthropic::verify()`, `Gemini::verify()`. A 401/403 is `ProviderError::InvalidAuthentication`.
- Name: `state.instructions.name`, saved with `api.saveInstructions` (Settings → Profile). Language: `core/i18n.ts` `setStoredLanguage` + reload (Settings → Appearance), the list from `chat_ui_languages`.
- Preferences: `core/prefs.ts` (`flag`, `choice`, `json`) over local storage; `showAdvanced` lives there too.
- Built-in local models: `settings/models.ts` `localModelsCard()` (download, progress, cancel).

## Goals / Non-Goals

**Goals:** a four-step, skippable, keyboard-usable welcome on a fresh profile; a key checked before it is saved, without spending tokens; the place and "programmer" choices stored for later packages; reopenable from Settings.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. A pure step model in `core/welcome.ts`

Layer `pages/app/core/` (imports only `core/prefs.ts` and generated types). It exports:

```ts
export const STEPS = ['place', 'service', 'profile', 'ready'] as const;
export type Step = (typeof STEPS)[number];
export const PLACES = ['personal', 'work', 'study'] as const;
export type Place = (typeof PLACES)[number];
export function nextStep(step: Step): Step | null;      // null after 'ready': finished
export function previousStep(step: Step): Step | null;  // null before 'place'
export function shouldShowWelcome(s: { done: boolean; resumeAt: Step | null; providers: Provider[] }): boolean;
export const welcomeDone: Pref<boolean>;       // 'cortex.welcome.done'
export const welcomeResume: Pref<Step | ''>;   // 'cortex.welcome.step': the step to reopen after a reload
export const workPlace: Pref<Place | ''>;      // 'cortex.welcome.place'
export function finishWelcome(): void;         // done = on, resume cleared (finished or skipped alike)
export async function connectService(deps, vendor, key): Promise<ConnectResult>;
```

Show condition: `!done && (resumeAt !== null || no provider is set up)`, where "set up" is a provider that is `ready`, has a saved key or is enabled. The resume clause exists because step 3's language change reloads the window after step 2 may already have connected a provider. A profile that already has providers (every existing installation) never sees it.

`connectService({ check, save }, vendor, key)`: an empty key is refused without a call; otherwise `check` (the backend command), and only on `valid` `save` (the existing `saveProvider` with `enabled: true` and the key). Returns `{ ok: true }` or `{ ok: false, reason }`. The dependencies are passed in so the test stubs the provider.

`programmer` is declared in `core/prefs.ts` (`flag('cortex.programmer', false)`) beside `showAdvanced`, because R2.7's sidebar reads it too.

Why local storage and not a Rust settings file: these are the window's conveniences (as `showAdvanced` and the language already are), nothing in Rust reads them, and R2.1 is reshaping the Rust settings files in parallel. A reset that clears local storage on a profile with providers still does not show the welcome.

### D2. The dialog in `pages/welcome.ts`

Layer `pages/app/pages/` (imports `core/`, `ui/`, `settings/models.ts` for `localModelsCard`). `openWelcome(from?: Step)` builds a full-window overlay (`.welcome-backdrop` > `.welcome` with `role="dialog"`, `aria-modal`, `aria-labelledby` the step's heading) and owns its keys, not `ui/overlay.modal` (whose Escape closes and whose backdrop click closes; a misclick must not end the welcome).

Layout: a step counter ("Step 2 of 4") with four dots, the step's heading and body, then a footer with Back (hidden on step 1), Skip (this step), and the step's main button; "Skip setup" in the top right ends it at once.

- **place**: a radio group of three cards (Personal, Work, Study) with one line each. Continue stores the choice; Skip stores nothing.
- **service**: a two-option radio group, "A service on the internet" / "On this computer". Internet: a `select` of the cloud providers with `checksKey` (OpenAI, Anthropic, Google Gemini, Mistral first, as in §3.8), a password field, the provider's "Where do I get a key?" link, a status line (`aria-live="polite"`), and "Check and continue" (Enter in the field does the same). On `ok` the models are reloaded and the next step shows; on failure the message for the reason stays and focus returns to the field. On this computer: `localModelsCard()` and a line pointing to Settings → Providers & models for Ollama or LM Studio; Continue.
- **profile**: Name (prefilled from `state.instructions.name`) and Language (`Automatic`, English, and `chat_ui_languages`). Continue saves a changed name with `api.saveInstructions`; a changed language is stored, `welcomeResume` is set to `ready` (the step after the one just completed), the window reloads in the new language and `main.ts` reopens the welcome there.
- **ready**: "Almost ready", a `switchInput` "I'm a programmer" with its line ("Shows Code in the sidebar, for repositories and coding tasks."), and "Start your first chat", which finishes, navigates home and focuses the composer.

Keys: Escape = Back (on step 1 it is "Skip setup"); Tab moves through the dialog (focus is kept inside it: Tab from the last control goes to the first); radio groups use native radios, so arrow keys move between options; each step focuses its first control.

Messages for the check's reasons: `refused` "The service refused this key. Check that you copied all of it, or create a new one."; `unreachable` "Could not reach the service. Check your internet connection and try again."; `failed` "The service answered with an error. Try again in a moment, or set it up later in Settings."; `empty` "Paste the key first."; `unsupported` "This service's key cannot be checked here; set it up in Settings → Providers & models.".

### D3. The token-free key check in Rust

New `src-tauri/src/chat/models/key_check.rs`, layer `chat/models` (uses only `rig_core` and `providers.rs` beside it).

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum KeyCheck { Valid, Refused, Unreachable, Failed, Unsupported }

pub(crate) fn can_check(vendor: &str) -> bool;
pub(crate) async fn check(vendor: &str, key: &str, base_url: Option<&str>) -> KeyCheck;
```

`check` picks rig's client by vendor: `anthropic` → `AnthropicConfig`, `gcp.gemini` → `GeminiConfig`, otherwise the OpenAI-shaped dialect `wire::by_name(vendor)` when its `verify_path` is not empty; anything else (local servers, Perplexity) is `Unsupported`. A user base URL is applied with the same `normalize_base_url` the completions use. It calls `verify()` under a 20-second timeout and classifies: `Ok` → `Valid`; `InvalidAuthentication` → `Refused`; `Http` (no reply) or timeout → `Unreachable`; anything else → `Failed`. The key is never logged or stored by this path.

`ProviderView` gains `checks_key: bool` (`can_check(vendor)`), so the window does not keep its own list.

Command (thin), in `chat/commands/providers_commands.rs`:

```rust
#[tauri::command]
pub async fn chat_check_provider_key(app: AppHandle, vendor: String, api_key: String) -> Result<KeyCheck, String>
```

Unknown vendor → error; otherwise `check(vendor, key, saved base URL)`. `scripts/generate-commands.py` registers and permits it (same file, so the existing capability covers it); `scripts/generate-types.sh` exports `KeyCheck` and the new field.

Approval and sandboxing: the command runs no programs and reads no files; it sends one request to the provider the user picked, with the key the user pasted, when the user presses the button (the same trust as Settings' "Test", which spends tokens). Nothing is saved unless the check says `Valid`.

### D4. Startup and Settings

`main.ts`: after the lists load, `if (shouldShowWelcome({ done, resumeAt, providers }))` → `openWelcome(resumeAt ?? 'place')`; else the old `if (!state.models.length) openSettings('providers')`. The providers list is one `api.providers()` call, made only when `done` is off, so existing profiles pay nothing.

`settings/providers.ts` `renderProviders`: with `showAdvanced` on, a card "Welcome" ("Walk through the first-run setup again: where you work, a service, your profile.") with "Set up again", which closes Settings and opens the welcome at step 1. Re-running it does not clear earlier choices; skipping it again leaves them.

### D5. Suggestions by place

`chat/home-view.ts`: the first suggestion depends on `workPlace`: personal "Plan a week of simple dinners", work "Draft a clear email to my team about a delay", study "Make a study plan for my next exam"; none when unset. The rest is unchanged.

## Risks / Trade-offs

- A provider whose verify path needs more than a key (a gateway) answers `Failed`; the message points to Settings, where any setup still works.
- Local-storage preferences are per device; a second device shows the welcome only if it also has no providers, which a synced profile does not.

## Platforms

No platform-specific code: the dialog is the shared webview, the check is rig over reqwest, the key is saved through the existing keychain path (Secret Service on Linux, Keychain on macOS, Credential Manager on Windows).
