# Proposal: settings-basic-advanced

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.2. Report 04 M2 and §3.5 (with the card-by-card classification in §1.5 and wireframe 04), report 03 §6 ("Definições"), report 02 §3.2 (triage into essential and advanced), decision B8 in `docs/reports/DECISOES.md` (voice goes inside "Modelo"), and the canonical vision: "Definições: Básico (4 secções: Perfil, Aparência, Modelo, Privacidade e permissões; cerca de 15 definições) e Avançado. Um interruptor global 'Mostrar opções avançadas', desligado na primeira instalação." R2's "Feito quando" asks for exactly that: the basic settings have 4 sections and about 15 settings.

Today the dialog shows six sections (Profile, Providers & models, Audio, Permissions, General, Appearance) with about 45 cards and 230 controls to everyone. R2.1 (`settings-schema`) declared every setting once in Rust with a section and a level, but nothing acts on the level yet, and the sections are still today's six.

## What Changes

- **New sections in the schema.** Básico: Perfil, Aparência, Modelo, Privacidade e permissões. Avançado: Ferramentas e acesso, Pesquisa e documentos, Agentes e automação, Ligações, Atalhos e teclado, Atualizações, and Programador (under its own heading). Every setting moves to one of them, following report 04 §1.5/§3.5; voice (speech to text, text to speech) goes inside Modelo (B8). Providers & models, Audio, Permissions and General disappear as sections.
- **The basic level is exactly 15 settings**: Perfil 3 (your profile, notify when a reply is ready, launch at startup), Aparência 4 (language, theme, readability, accent colour), Modelo 4 (providers and API keys, built-in models, speech to text, text to speech), Privacidade e permissões 3 (files, privacy filter, your data), and the "Mostrar opções avançadas" switch itself, declared in the schema as a basic setting of the dialog rather than of a section.
- **"Mostrar opções avançadas" at the foot of the navigation** (the existing `showAdvanced` preference in `core/prefs.ts`, off on a new install). Off: the navigation lists the four basic sections and each shows only its basic settings, ending with "Show advanced options for this section" when it has any. On: the advanced sections appear under "Advanced" and "Developer", and the basic sections show their advanced settings after their basic ones.
- **The dialog draws each section from the schema**: a registry maps every setting id to the function that draws its card or row (a generated `SettingId` type makes a missing one a type error), and a section draws its visible settings in schema order. Cards are no longer tied to the module that used to draw a whole section.
- **The search finds everything, at any level.** With the switch off an advanced hit is marked "Advanced"; choosing it opens its section with that section's advanced settings shown for this visit, and offers "Always show advanced options" without turning the switch on by itself.
- **Callers that open a section** (`openSettings('providers' | 'audio' | 'permissions')` from the composer, footer, home view, Ctrl+K and the Connectors page) name the new sections and, where they meant one card, that setting.
- Strings in five languages (European Portuguese with "tu").

## Capabilities

### New Capabilities

- `settings/levels`: the basic and advanced levels of the settings dialog: what each level shows, the switch, the per-section reveal, and the search across levels.

### Modified Capabilities

- `settings/schema`: the dialog's sections are the basic and advanced ones (not today's six), and levels are applied rather than only declared.

## Impact

- `src-tauri/src/settings/schema.rs`: new sections, settings moved, four settings added (show advanced options, always allowed tools, agent workbench, reset), a dialog-level setting (no section), and a generated `SettingId` union; still compiled for tests only (see design D1).
- Generated `core/generated/ipc.ts` and `core/generated/settings.ts`.
- Webview: `settings/index.ts` (navigation by level, switch, reveal, search marks), `settings/schema.ts` (pure level lookups), new `settings/cards.ts` (the id → renderer registry and the section drawing), the section modules (`profile.ts`, `providers.ts`, `audio.ts`, `permissions.ts`, `general.ts`, `appearance.ts`) export their cards instead of drawing whole sections, callers of `openSettings`, `webview/styles/app/settings/settings.css`.
- `src-tauri/i18n/{pt,es,fr,de,ar}.json` and `catalog.json`.
- All three desktop platforms alike; nothing platform-specific.
- The `settings/schema` delta modifies requirements that `settings-schema` adds: archive that change first.

## Out of scope

- Moving MCP, OpenAPI, calendars, web search and the messengers out of Settings into the Ligações hub (R2.8); until then they sit in the advanced section "Ligações".
- Collapsed advanced cards with a state summary ("3 de 15 ligados"); advanced cards are drawn open.
- A new "Default profile" card (Rápido · Equilibrado · Inteligente and "Privado" in Settings): the composer's picker already holds both, and the profile → model map stays the advanced "Model profiles" card.
- Removing settings report 04 marks "Remover ou fundir" (clock, settings shortcut, follow while streaming, emoji style, voice orb colour): they move to advanced; deleting them is R8.
- The simple mode elsewhere (sidebar, composer, menus: R2.3, R2.6), and the switch in the profile menu and Ctrl+K.
- Settings migrations: none; the stored `cortex.showAdvanced` preference keeps its key.
