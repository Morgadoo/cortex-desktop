# Design: code-entry-visibility

## Context

On `master` after R2.6:

- `core/pillars.ts → codeVisible({ advanced, programmer, codeSessions })` returns `advanced || programmer || codeSessions > 0`; `navEntries()` adds Código while it is the pillar in use.
- `shell/sidebar.ts` builds the conditions inline from `showAdvanced`, `programmer` (`core/prefs.ts`, keys `cortex.showAdvanced` and `cortex.programmer`) and `state.conversations.filter((c) => c.workdir).length`.
- `shell/search.ts` lists Chat, Projects, Code and Agents unconditionally among its actions.
- `cortex.programmer` is written only by the welcome's last step (`pages/welcome.ts`).
- The settings schema (`src-tauri/src/settings/schema.rs`) has fifteen basic settings, a count its tests and `settings/levels` pin.

## Goals / Non-Goals

**Goals:** the canon's three ways and nothing else; one place that reads the conditions; the palette agrees with the sidebar; "I'm a programmer" reachable after the welcome.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. "Opens a repository" is "a Code session exists"

In Cortex a folder is opened for code work only by starting a Code session in it (the Code home's folder picker, a `cortex://new?mode=code` link, or importing Claude Code/Codex sessions, which become Code sessions). So the existence of a Code session is the observable event the canon describes.

Alternatives considered:

- *Only folders with a `.git`*: the webview would need an IPC call per sidebar draw (or a new field on every chat summary) to learn it, and a Code session in a plain folder is just as much code work; it would also make the entry flicker if a repository were moved. Rejected.
- *Picking a folder in the Code home*: that view is reachable only while Código is the pillar in use, when the entry already shows; until a message is sent nothing is stored. It adds nothing.

Archived sessions count (they still exist and are listed in Archived); deleting the last one, with the other two conditions off, hides the entry again, which matches "only the entry is hidden".

### D2. One reader of the conditions

`core/pillars.ts` gains `codeSessionCount(chats)` (pure, tested) and keeps `codeVisible`/`navEntries` pure. `shell/nav.ts` (layer: shell) gains `navConditions()`, which reads `showAdvanced`, `programmer` and `state.conversations` and calls `codeSessionCount`. `shell/sidebar.ts` and `shell/search.ts` both call it. `core/pillars.ts` stays free of storage and DOM so its tests need no window.

### D3. The palette's pillar actions follow `navEntries`

`shell/search.ts` builds its four pillar actions from `navEntries(navConditions(), state.pillar).pillars`, so Code is offered exactly when the sidebar shows it (including while Código is in use). A pure `palettePillars(conditions, current)` in `core/pillars.ts` returns that list, so the rule is unit-tested; the labels, icons and shortcuts stay in `search.ts`. The keyboard shortcut is not touched: R2.6's "Reaching Code with its entry hidden" still holds.

### D4. "I'm a programmer" in Settings → Profile, at the advanced level

A new setting `i-m-a-programmer` (label "I’m a programmer", keywords "programmer developer coding code repository git sidebar", a switch, default off) in Profile, after "Autocomplete as you type". Its card is a row with the welcome's description, bound to `programmer` in `core/prefs.ts`; changing it calls `changed()` so the sidebar redraws.

The settings search matched only the English label and keywords, so a Portuguese user searching "programador" found nothing (found during the app check). `settings/schema.ts → searchSettings` now also matches the label and keywords as translated into the interface language (`core/i18n.ts → translate`, which the keyword translations in `src-tauri/i18n/*.json` already feed); the translator is a parameter so the test passes a fixed map. This modifies `settings/levels` ("The search finds settings at every level").

Why advanced, although the canon names "sou programador" as a way for everyone: config.yaml's "simple by default" asks a new option to be advanced unless every user needs it, and most users never will. It stays reachable without the advanced switch: the settings search finds it at every level, and Profile's "Show advanced options for this section" shows it for the visit (settings/levels). The welcome already asks the question to every new user. Keeping it advanced also keeps the basic level at fifteen settings, so `settings/levels` and `settings/schema` need no change.

The window keeps the preference in local storage (per device), as the welcome does; Rust declares only its schema entry. The TypeScript schema test checks the declared default against `programmer.get()` with nothing stored.

### Layers, approval and platforms

All new code is in existing modules of the core and shell layers, plus a settings card (settings layer); nothing runs commands, reads files or lets a model act. Linux, macOS and Windows behave alike.

## Risks / Trade-offs

- A user who opens one Code session by curiosity keeps Código in the sidebar until they delete it. Accepted: it is what the canon says, and the entry is one line.
- Settings → Profile gains an advanced row; the basic count is unchanged.
