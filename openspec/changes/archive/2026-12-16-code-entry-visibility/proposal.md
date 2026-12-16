# Proposal: code-entry-visibility

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.7. The canonical vision §1: "Código aparece quando a pessoa diz 'sou programador' nas boas-vindas, quando abre um repositório, ou quando liga 'Mostrar opções avançadas'. O pilar existe sempre; só a entrada fica escondida." Report 04 L1 (navigation by pillars; the Ctrl+K "Switch to…" actions in `shell/search.ts`).

R2.6 (`pillar-sidebar`) put the rule for the Código entry in one function, `core/pillars.ts → codeVisible()`, and left two gaps for this package:

- "I'm a programmer" can only be set in the welcome. Someone who skipped the welcome, or answered it before they started coding, has no way to say it again short of turning on advanced options.
- Ctrl+K always offers the Code pillar, so a fresh install that hides Código in the sidebar still advertises it in the command palette.

## What Changes

- **The three ways, exactly.** `codeVisible()` holds when advanced options are on, or "I'm a programmer" is on, or a repository has been opened. "A repository has been opened" means at least one Code session exists (a chat with a working folder, archived or not, including imported Claude Code and Codex sessions). The design (D1) says why this, and not a `.git` check, is the canon's "abre um repositório".
- **One reading of the conditions.** A single helper builds the conditions from the stored preferences and the chat list, used by the sidebar and by Ctrl+K, so the two cannot disagree.
- **Ctrl+K follows the pillars.** The palette's pillar actions are the pillars the sidebar shows: with Código hidden, Ctrl+K offers no Code action. The Code shortcut (Ctrl+Shift+3) still opens the pillar, as R2.6 specified.
- **"I'm a programmer" in Settings.** A switch in Settings → Profile, at the advanced level, bound to the same stored preference as the welcome's switch; turning it on or off redraws the sidebar at once.
- **Settings search in the interface language.** The settings search also matches the translated label and keywords, so "programador" finds "Sou programador".
- No new strings: the switch reuses the welcome's label and description, already in five languages.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `shell/navigation`: the Code entry's condition names the three ways and where "I'm a programmer" is set; the command palette offers only the pillars the sidebar shows.
- `settings/levels`: the search matches the interface language too.

## Impact

- Webview: `core/pillars.ts` (and its test), `core/prefs.ts` (comment), `shell/nav.ts`, `shell/sidebar.ts`, `shell/search.ts`, `settings/profile.ts`, `settings/schema.ts`.
- Rust: one setting added to `src-tauri/src/settings/schema.rs`, and the generated `core/generated/settings.ts`.
- No stored format, no migration, no network call. Linux, macOS and Windows alike.
- The delta modifies `shell/navigation`, which `pillar-sidebar` adds: archive that change first.

## Out of scope

- Detecting Git repositories on disk, or grouping Code sessions by repository (R3.3).
- Hiding Code-only settings or actions other than the palette's pillar entries (the Developer section is already advanced).
- The welcome itself (unchanged; it keeps storing the same preference).
- Data or settings migrations (none: the preference key is the one the welcome already writes).
