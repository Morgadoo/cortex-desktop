# Design: settings-basic-advanced

## Context

See proposal.md for why. Current behaviour, `master` at `c701f23` (R2.1 merged):

- `src-tauri/src/settings/schema.rs` declares six sections and 60 settings, each with a level (14 basic); the module is `#[cfg(test)]`: only its tests and the export read it. `scripts/generate-types.sh` writes the window's copy to `core/generated/settings.ts`.
- `settings/index.ts` builds the navigation (groups "General settings", "App settings") and the search from the schema, and draws a section by calling its module's `render…(content)`, which appends every card of the old section, built by hand.
- `core/prefs.ts` has `showAdvanced` (`cortex.showAdvanced`, off by default). The only switch for it is a row at the end of Settings → General; it shows the token counter, Code's Debug panel, "See all models" and the "Model profiles" card (R2.4).
- Several drawn rows and cards are not in the schema (the reviewer and Auto model cards, Always allowed tools, Agent workbench, Backdrop, Reset, and the rows "Enable quick ask", "Settings shortcut", "Play a sound with it", "Follow answers as they stream"); they ride with the setting they belong to (D3).

## Goals / Non-Goals

**Goals:**
- Básico: four sections, exactly 15 settings, including the switch; everything else reachable with the switch on.
- The schema stays the one place that says which section and level a setting has; the dialog draws from it.
- The search finds every setting at any level, and says when a hit is advanced.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. The schema's new sections and levels

`SettingsSection` becomes `Profile, Appearance, Model, Privacy` (level basic, group `""`: no heading, as in wireframe 04) and `Tools, Search, Agents, Connections, Shortcuts, Updates, Developer` (level advanced, group "Advanced"; Developer is report 04 §3.5's "Programador", one section, so it takes no heading of its own: a "Developer" heading over a single "Developer" entry only repeated it). Labels: Profile, Appearance, Model, Privacy & permissions, Tools and access, Search and documents, Agents and automation, Connections, Shortcuts and keyboard, Updates, Developer.

Where each setting goes (schema order is the drawing order inside a section and the search's order; **B** basic, the rest advanced):

| Section | Settings |
|---|---|
| Profile | **your-profile**, **notify-when-a-reply-is-ready**, **launch-at-startup**, suggest-follow-ups, autocomplete-as-you-type, sync-between-devices, set-up-again *(R2.9's "Set up again": the welcome walks through where you work, a service and the profile, so it sits with the profile)* |
| Appearance | **language**, **theme**, **readability**, **accent-colour**, background-and-palette, material, emoji, voice-orb-colour, clock |
| Model | **providers-and-api-keys**, **built-in-models**, **speech-to-text**, **text-to-speech**, model-profiles, backup-model, images-and-voice, defaults-for-every-chat, voice-conversation, wake-word |
| Privacy | **files**, **privacy-filter**, **your-data**, uploaded-files, shared-links, encrypt-data, storage-and-backups, new-chats-are-temporary |
| Tools | terminal, computer-use, always-allowed-tools *(new)*, open-links-in-app |
| Search | semantic-search, document-extraction |
| Agents | agent-workbench *(new)*, vault |
| Connections | web-search, mcp-servers, openapi-servers, calendars-and-contacts, telegram, slack, discord |
| Shortcuts | quick-ask-shortcut, keyboard-shortcuts, vim-keys, dictation-anywhere |
| Updates | updates-and-diagnostics, update-channel, check-for-updates-at-start, activity-log, reset *(new)* |
| Developer | your-tools, functions, hooks, local-api, acp-agents, import-coding-sessions |
| *(the dialog)* | **show-advanced-options** *(new)* |

That is 3 + 4 + 4 + 3 + 1 = **15 basic settings**, the canonical "cerca de 15", and report 04 §3.5's sections. Choices against the sources, where they disagree:
- **Voice in Model (B8)**: speech to text and text to speech are basic; voice conversation and the wake word are advanced cards of Model; dictation anywhere is a shortcut (§3.5, "Atalhos e teclado").
- **Terminal stays advanced** (§1.5 "Avançado → Ferramentas e acesso", R2.1's level). §3.5's basic "pedir antes de executar comandos" is not a setting: every command asks unless allowed, whatever the switch.
- **Built-in models stay basic** (§1.5 "Essencial → Modelo → No computador (privado)"): it is how "Privado (no computador)" gets a model.
- **R2.9's welcome card ("Set up again")** was drawn in Providers & models with the switch on; it becomes the advanced setting `set-up-again` of Profile. Its card closes Settings before opening the welcome, so `CardContext` also carries `close()`.
- **Sync goes to Profile, the rest of the old Profile's data cards to Privacy** (§1.5 destinations). **Clock and voice orb colour go to Appearance** (advanced; their removal is R8).
- The connectors (web search, MCP, OpenAPI, calendars, messengers) wait in "Connections" for R2.8 to move them to the Ligações hub.

`SettingDef.section` becomes `Option<SettingsSection>`: `None` only for `show-advanced-options`, which is a control of the dialog (at the foot of its navigation), not of a section. The alternative, filing it under some section, would make the search say " · Profile" for a switch that is not there.

**The module stays `#[cfg(test)]`.** Nothing in Rust reads the schema in this package either: levels, the switch and the dialog all live in the window, which reads the generated copy. Compiling it into the app would need `allow(dead_code)` for data nothing reads; the gate is lifted by the first Rust reader (`cortex-desktop config`).

Layer: unchanged (`settings/` of the app crate).

### D2. A generated `SettingId` type

The export test also writes `export type SettingId = "your-profile" | …;` (in schema order) into `core/generated/settings.ts`. The registry of D3 is a `Record<SettingId, …>`, so a setting added to the schema without a way to draw it, or a renderer for an id the schema lacks, is a type error, as R2.1 did for sections (`Record<SettingsSection, …>`). `openSettings(section, focus?: SettingId)` uses it too. The strings scanner already reads `settings.ts`; ids are kebab-case code values it skips.

### D3. Cards registry: `settings/cards.ts`

```ts
type Drawn = Node | null | (Node | null)[];
type Card = ((ctx: CardContext) => Drawn | Promise<Drawn>) | { within: SettingId };
interface CardContext {
  once<T>(key: string, load: () => Promise<T>): Promise<T>; // shared data, loaded once per drawing
  redraw(): void;                                           // draw the section again (theme, accent)
}
export const CARDS: Record<SettingId, Card>;
export async function drawSettings(content, ids: SettingId[], ctx): Promise<void>;
```

- Each section module exports its cards (`profileCards`, `providerCards`, `audioCards`, `permissionCards`, `generalCards`, `appearanceCards`) as `{ id: card } satisfies Partial<Record<SettingId, Card>>`; `cards.ts` spreads them into the full record. The modules keep their names and files (renaming them all would only make the diff harder to read); they now say "cards of", not "the section".
- Shared state stays shared through `ctx.once`: the app settings (Files and Terminal, General's rows), the audio form (speech to text and text to speech share one form, its Test and Save buttons ride with text to speech), the provider list.
- `{ within: id }` marks a setting drawn inside another setting's card (the update channel and the update check inside "Updates and diagnostics"); it draws nothing itself, and the search still finds its row by its label.
- Rows: a card function may return rows (`.setting-row`); consecutive rows are wrapped into one card, so General's switches regroup by section without each becoming a card of its own.
- Settings not in the schema ride with the one they belong to: the reviewer and Auto cards with backup-model, Backdrop with background-and-palette, "Play a sound with it" with notify, "Follow answers as they stream" with suggest-follow-ups, "Enable quick ask" and "Settings shortcut" with quick-ask-shortcut, the intro paragraphs with the first card of their topic. "Import coding sessions" leaves the "Your data" card (basic) for a card of its own in Developer, built from the strings it already had.

Layer: `settings/` of the window (interface), like the modules it gathers; `scripts/check-import-cycles.mjs` keeps the modules from importing `cards.ts` back.

### D4. Levels in the dialog: `settings/index.ts` and `settings/schema.ts`

Pure lookups in `schema.ts` (tested without a window):
- `visibleSections(advanced)`: basic sections, plus the advanced ones when `advanced`.
- `sectionSettings(section, level)`: the section's settings in schema order, basic only or all.
- `hasAdvanced(section)`.

The dialog:
- Navigation from `visibleSections(showAdvanced.get())`, a heading at each change of group (none for `""`). At its foot, below the list, a row "Show advanced options" with a switch (`showAdvanced`); turning it on or off redraws the navigation and the open section, and calls `changed()` as the old row did (open chats redraw their header). If the open section is advanced when it goes off, Profile opens.
- A section draws `sectionSettings(section, advanced || revealed)`. With the switch off and advanced settings hidden, the section ends with a link button "Show advanced options for this section"; it reveals them for this visit of the section (a `revealed` set, not stored), after a small "Advanced" heading.
- When advanced settings are shown only because of a reveal or a search (switch off), the "Advanced" heading carries "Always show advanced options", which turns the switch on. An advanced section opened while the switch is off (from the search or `openSettings`) starts with the same heading and button.
- `openSettings(section = 'profile', focus?)`: with `focus`, the section opens revealed when `focus` is advanced, and the card is scrolled to and flashed, as a search hit does.
- Scrolling to a setting uses a `data-setting` mark that `drawSettings` puts on the first element each setting draws, not its English label: the label match R2.1 kept found nothing once the interface was translated ("Vault" is drawn as "Cofre"). A setting drawn inside another's card (`within`) falls back to its label, in English or translated. A search hit's section name is its own text node, so it is translated too.

### D5. The search across levels

The search keeps R2.1's matching (every word in label + keywords, schema order) over all settings, whatever the switch. Choice: **show advanced hits, marked**, rather than hide them: report 04 §3.5 and wireframe 04 rule 3 ("a pesquisa encontra tudo, mesmo com o interruptor desligado, e abre esse resultado sem mudar o modo global"), and hiding would leave a setting the user knows exists unreachable until they guess the switch. With the switch off an advanced hit gets a tag "Advanced"; choosing it opens its section revealed (D4), and the heading there offers "Always show advanced options" rather than flipping the switch as a side effect of searching. The switch itself (`show-advanced-options`, no section) is a hit too: choosing it flashes the switch at the foot of the navigation.

### D6. Callers of `openSettings`

`'providers'` → `'model'` (with `providers-and-api-keys` from the composer and home view), `'audio'` → `'model'` with `speech-to-text` (dictation), `'permissions'` → `'privacy'` (footer), the Connectors page's "Add" → `'connections'` with `mcp-servers`, Ctrl+K "Recently deleted" → `'privacy'` with `storage-and-backups`. The `Section` type is the generated `SettingsSection`, so a stale name is a type error.

### D7. Tests

- Rust (`schema.rs`): the basic sections are exactly Profile, Appearance, Model, Privacy and the advanced ones all the others; exactly 15 basic settings, by id; no basic setting in an advanced section; only `show-advanced-options` has no section; every declared section is used; the earlier checks (unique ids and labels, choice defaults, Rust-owned defaults) stay.
- TypeScript (`settings/schema.test.ts`): `visibleSections(false)` is the four basic sections and the settings they show with the switch off are 15 with the switch counted, asserted against the schema; with the switch on every setting is in a visible section's list; the search finds advanced settings with the switch off and marks their level; `show-advanced-options` is found by "advanced"; the R2.1 search tests stay. `showAdvanced` reads off with nothing stored and matches the schema's default.
- `Record<SettingId, Card>` and `Record<SettingsSection, …>`: completeness checked by `npm run typecheck`.

### Platforms, privacy and approval

Nothing platform-specific; no new command, no network call, no file access, no model action. The switch is the existing local preference.

## Risks / Trade-offs

- **Bigger diff in the section modules**: each moves from "append every card" to "export each card". The cards' own code is unchanged; only who calls them changes. The app check walks every section at both levels.
- **Cards with side effects on creation** (watchers in Appearance) now run only for the cards drawn, which is fewer than before.
- **The schema can drift from the cards**: the typed registry catches a missing renderer; a card drawing settings the schema does not name is caught only by review.
- **Parallel packages** touching Settings (R2.9 may add a "show welcome again" entry) add it as a schema setting with a card in the registry; the schema remains the one place.
