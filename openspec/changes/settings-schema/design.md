# Design: settings-schema

## Context

See proposal.md for why. Current behaviour, `master` at `ee42746`:

- `webview/pages/app/settings/index.ts` holds `SECTIONS` (six sections: Profile, Providers & models, Audio in the group "General settings"; Permissions, General, Appearance in "App settings", each with an icon) and `SETTINGS_INDEX` (60 `[label, section, keywords]` triples). The search box filters the index by every typed word against `label + keywords`; a hit opens its section and scrolls to the first card heading or row label that starts with the hit's label, then flashes it.
- Each section is drawn by its own function (`renderProfile`, `renderProviders`, …); cards are built by hand with `card`, `row` and `switchInput`.
- Setting values live in several places: device and account settings (`src-tauri/src/settings.rs`), chat files in Rust (browser preferences, diagnostics preferences), and the window's local storage (`core/prefs.ts`, `core/state.ts`, `theme/`).
- One card is already advanced-only: "Model profiles" (R2.4), drawn by `settings/providers.ts` only while `prefs.showAdvanced` is on.
- The translation layer (`core/i18n.ts`) translates text nodes found in `src-tauri/i18n/catalog.json`, which `scripts/ui-strings.mjs` collects from the string literals under `webview/pages/app/`, `core/generated/` excluded. The index's labels and keywords are in the catalogue today.
- `scripts/generate-types.sh` runs the ts-rs `export_bindings` tests with `TS_RS_EXPORT_DIR` set and concatenates the files into `core/generated/ipc.ts`; `--check` compares instead of writing.

## Goals / Non-Goals

**Goals:**
- One declaration of the dialog's sections and settings, in Rust, with a level and a section for every setting, which R2.2 and later `cortex-desktop config` can read.
- The window's copy generated from it and checked in CI, like the IPC types.
- The dialog opens and looks exactly as today; the search finds the same settings in the same order.

**Non-Goals:**
- Any visible change, drawing cards from the schema, or storing values through it (see proposal, Out of scope).

## Decisions

### D1. The schema in `settings/schema.rs`, constant data

```rust
pub enum SettingsSection { Profile, Providers, Audio, Permissions, General, Appearance } // "profile", …
pub enum SettingLevel { Basic, Advanced }                                            // "basic", "advanced"
pub struct SectionDef  { id: SettingsSection, label: &'static str, icon: &'static str, group: &'static str, level: SettingLevel }
pub struct SettingDef  { id: &'static str, section: SettingsSection, level: SettingLevel, label: &'static str, keywords: &'static str, value: SettingValue }
#[serde(tag = "type")]
pub enum SettingValue {
    Switch { default: bool },
    Choice { options: &'static [&'static str], default: Option<&'static str> }, // None: decided at run time
    Text { default: &'static str },
    Group,   // a card of several values (the provider list, readability): no single default
    Action,  // something to do, not a value (export, import, reset)
}
pub struct SettingsSchema { sections: &'static [SectionDef], settings: &'static [SettingDef] }
pub const SCHEMA: SettingsSchema = …;
```

- Plain `const` data: no statics, nothing to initialise, the same at compile time on every platform.
- `label` is the English text the dialog shows. In this app the English text *is* the translation key (the catalogue is keyed by it), so the "label key" and the label are the same string; a translated label stays the i18n layer's job.
- Ids are kebab-case and stable (`launch-at-startup`), unique across sections, so R2.2 and a future `cortex-desktop config` can name a setting without its label.
- Sections carry a level too, all `basic` today, so R2.2's advanced-only sections ("Ferramentas e acesso", "Atalhos e teclado", …) fit without changing the shape.
- `group` is the heading text above a run of sections; R2.2 will change the groups, so it stays text rather than an enum.
- Defaults are declared only where a setting is one value. Where Rust already names the default, the schema uses that constant (`DEFAULT_SEARCH_SHORTCUT`); the others are checked by tests against the code that reads the value (D5). The update channel's default depends on the build (a preview build follows previews), so it is `None`.
- The setting order is the order of today's search index, which is the order the search lists hits in.
- Levels follow report 04 §1.5 and §3.5: "Essencial" is `basic`; "Avançado", "Programador" and "Remover ou fundir" are `advanced`; where §3.5 overrides §1.5 ("Sugerir perguntas seguintes" goes to Avançado) §3.5 wins. That gives 14 basic settings, close to the canonical "cerca de 15". Nothing reads the level in this package.

Layer: `settings/` of the app crate (docs/architecture.md, "The rest of the app crate"); it depends on nothing but `serde` and its own constants. Since nothing in the app reads it yet (the export runs as a test, D2), the module is compiled under `#[cfg(test)]` rather than carrying dead code into the binary; R2.2 or `cortex-desktop config` lifts the gate when they read it in Rust.

### D2. Export: types through ts-rs, values through a generated module

ts-rs writes types, not values. The types (`SettingsSection`, `SettingLevel`, `SectionDef`, `SettingDef`, `SettingValue`, `SettingsSchema`) derive `ts_rs::TS` under the `typescript` feature and land in `ipc.ts` like every other IPC type. A test named `export_bindings_settings_schema` (so the script's `export_bindings` filter runs it) serialises `SCHEMA` with `serde_json` and writes `core/generated/settings.ts`:

```ts
// Generated by scripts/generate-types.sh from src-tauri/src/settings/schema.rs; do not edit.
import type { SettingsSchema } from './ipc';

export const SETTINGS_SCHEMA: SettingsSchema = {
  sections: [ { id: "profile", label: "Profile", … }, … ],
  settings: [ … ],
};
```

The test writes into a `schema/` folder under `TS_RS_EXPORT_DIR`, which the script's `*.ts` glob for `ipc.ts` does not match; the script then writes or compares `settings.ts` as it does `ipc.ts`, so `generate-types.sh --check` fails when either is stale. Without `TS_RS_EXPORT_DIR` the test writes nothing. Object keys are written without quotes (`label: "Profile"`) so the strings scanner can tell a property from its value (D4).

### D3. The window reads the schema through `settings/schema.ts`

A pure module (no DOM), so its behaviour is unit-tested:

- `SECTIONS`, `SETTINGS`: the generated arrays.
- `sectionDef(id)`: a section's label, icon and group.
- `searchSettings(query)`: today's matching, unchanged: lower-cased, split on spaces, every word must occur in `label + " " + keywords`; hits in schema order; an empty query finds nothing.

`settings/index.ts` drops `SECTIONS` and `SETTINGS_INDEX`, builds the navigation from `SECTIONS` (groups as headings, in order) and the hit list from `searchSettings`. The `Section` type becomes the generated `SettingsSection` (re-exported as `Section` so callers of `openSettings` do not change). Which function draws a section becomes a `Record<SettingsSection, …>`, so a section added to the schema without a renderer is a type error.

### D4. The translation catalogue keeps the same strings

`scripts/ui-strings.mjs` excludes `core/generated/` because it held only type declarations. It now also reads `core/generated/settings.ts` (the one generated file with interface text). The schema's code values (ids, section and level names, icon names, choice options) are lower-case identifiers, which the scanner already takes for code, so no new rule is needed. Labels, group headings and keywords stay in the catalogue, so `catalog.json` and the five translation files do not change; `node scripts/ui-strings.mjs --check` proves it.

### D5. Tests

- Rust (`schema.rs`): every setting has a section that exists in `sections` and a level; ids unique; labels unique; keywords non-empty and lower-case; every section has at least one setting; a choice's default is one of its options; defaults that Rust owns match the code that reads them (`DeviceSettings::default().launch_at_startup`, `inapp_browser::Prefs::default().in_app`, `DiagnosticsPrefs::default().update_checks`, the update channel options matching `UpdateChannel`'s serialised names); 14 basic settings, matching report 04 §3.5 ("about fifteen") so a change to the split is deliberate.
- TypeScript (`settings/schema.test.ts`): the search finds each setting by its label and by each of its keywords; a word matching nothing finds nothing; hits keep schema order; every section of the schema has a definition; defaults the window owns match the preferences that read them with nothing stored (follow-ups, notifications, autocomplete, temporary chats, Vim keys, theme, material, clock).
- `LC_ALL=C bash scripts/generate-types.sh --check`: the window's types and values match Rust.

### Platforms, privacy and approval

Nothing platform-specific; no new command, no network call, no file read or written at run time, no model action. The schema is compile-time data plus a generated TypeScript file.

## Risks / Trade-offs

- **The schema can describe a card the section no longer draws** (or the reverse): the search then opens the section without flashing anything, as today with a stale index entry. The search test checks the schema against itself, not against the drawn cards; drawing cards from the schema is R2.2's or later work.
- **Defaults declared twice** (schema and the code that reads the value) can drift; the tests in D5 cover each one declared, and settings whose default cannot be stated as one value are `group`.
- **Generated data in `core/generated/`**: the strings scanner now reads one generated file; if the generator's output format changes (quoted keys), the catalogue check catches it.
