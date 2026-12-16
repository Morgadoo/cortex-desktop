# Proposal: settings-schema

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.1. Report 02 §5.4 (phase 2, "Esquema declarativo de definições (Rust → ts-rs)") and §5.2 ("As definições são declaradas uma vez, num esquema, e daí saem o diálogo, o índice de pesquisa, `cortex-desktop config` e os modos simples e avançado"); report 04 M2 and §3.5.

Today the settings dialog's sections (`SECTIONS`) and its search index (`SETTINGS_INDEX`, 60 entries) are two hand-written lists in `webview/pages/app/settings/index.ts`. Nothing says which settings are basic and which advanced, so R2.2 (`settings-basic-advanced`), which splits the dialog into Básico and Avançado behind "Mostrar opções avançadas", has nothing to read the split from. The canonical vision fixes Básico at four sections and about fifteen settings; to get there, every setting needs a declared section and level first.

## What Changes

- **One schema, declared in Rust.** A new module `src-tauri/src/settings/schema.rs` declares the dialog's sections and every setting the search finds: id, section, level (`basic` or `advanced`), label (the English text, which is the key of the translation catalogue), type with its default value, and search keywords.
- **Exported to TypeScript** on the existing `scripts/generate-types.sh` (ts-rs) path: the types go into `core/generated/ipc.ts`, the values into a new `core/generated/settings.ts`; `generate-types.sh --check` fails when the window's copy is out of date.
- **The dialog is built from it.** `settings/index.ts` takes its navigation and its search index from the schema; a new pure module `settings/schema.ts` does the lookups and the search, so they are tested without a window.
- **Levels are declared, not yet applied.** Each setting's level follows report 04's classification (§1.5 and §3.5), so R2.2 only has to read it. This package changes structure, not what the user sees: the same sections, in the same order and groups, with the same search results.

## Capabilities

### New Capabilities

- `settings/schema`: the settings schema, its export to the window, and the dialog's navigation and search built from it.

### Modified Capabilities

None.

## Impact

- New `src-tauri/src/settings/schema.rs` (settings/ module of the app crate), compiled for tests only (the export runs as a test) until something in the app reads it.
- `scripts/generate-types.sh` (writes and checks `core/generated/settings.ts`), `scripts/ui-strings.mjs` (reads the labels and keywords from the generated schema, so the catalogue keeps them).
- Webview: `settings/index.ts` (no more hand-written lists), new `settings/schema.ts` and `settings/schema.test.ts`, generated `core/generated/ipc.ts` and `core/generated/settings.ts`.
- No new user-facing strings; the translation catalogue is unchanged.
- All three desktop platforms alike; nothing platform-specific.

## Out of scope

- Showing or hiding anything by level, the Básico sections (Perfil, Aparência, Modelo, Privacidade e permissões), the "Mostrar opções avançadas" switch at the foot of the navigation, collapsed advanced cards and per-section "show advanced": R2.2 `settings-basic-advanced`.
- Moving MCP, OpenAPI, calendars and messengers to Ligações (R2.8), and `cortex-desktop config` reading the schema (later).
- Rendering the cards from the schema: each section keeps its own render function; the schema describes the cards, it does not draw them.
- Reading or writing setting values through the schema: values stay where they are stored today (Rust settings files, local storage); the schema's defaults are checked against them by tests.
- Settings migrations: none needed, nothing stored changes.
