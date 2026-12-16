# Proposal: home-and-footer-polish

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.17. Report 04 §5 (quick wins) Q7, Q9, Q10, Q11, Q12 and Q14:

- **Q7.** The sidebar footer names the provider of the chosen model under the user's name. On a fresh profile that is an internal group name, untranslated ("Agent programs"); with a model profile chosen (R2.4) it reads "Profiles". Neither tells the user anything; the month's spend does.
- **Q9.** With no model configured, the home screen shows the normal composer with a thin banner ("Add an API key or a local server to start chatting"); typing into it fails. A new user needs one clear way forward instead.
- **Q10.** The home screen shows four suggestions plus "Discover more", which opens five more, some of them for advanced users (CSV analysis, apps, scheduled briefs) and one a second entry point to connectors. Four everyday tasks are enough.
- **Q11.** Chat titles are written "in the message's language", so a Portuguese interface lists English titles whenever the user wrote in English, and the sidebar mixes languages.
- **Q12.** "Apps (Preview)" in the main navigation: R2.6 (`pillar-sidebar`) already removed it (Apps is a Library tab and a Ctrl+K action); this change only checks it stays out.
- **Q14.** The screenshots in `docs/screenshots/` predate the rename and the new navigation.

## What Changes

- **Footer: name and spend.** The footer button shows the user's name and, under it, this month's spend ("$1.23 this month"), summed from the chat list the window already holds (the same figures as the usage menu). With no spend known (no chat this month, or only models without prices) the line is left out. The provider name is no longer shown there.
- **Home with no models.** When no model is available, the home screen shows, in place of the composer, a short panel "Choose a service to start" with a button "Set up a model", which opens the welcome at its service step, and a link to Settings → Model for local servers and other services.
- **Exactly four suggestions.** The home screen shows four everyday tasks and no "Discover more". When the welcome's place is known, its suggestion leads and the other three follow. All of them are strings that already exist in five languages.
- **Titles in the interface language.** Each send carries the interface language; the title prompt asks for that language (English, Portuguese from Portugal, Spanish, French, German, …). An interface language the app has no name for keeps today's rule (the message's language).
- **"Apps" out of the navigation:** checked by a test (no change).
- **Screenshots:** `docs/screenshots/` taken again (the mini-app image becomes the home screen, design D5), from a test profile with sample content and no private data; `scripts/screenshot-pages.mjs` follows the pillar navigation (its views clicked the removed Work/Code/Agents tabs and "Context").
- New strings in five languages.

## Capabilities

### New Capabilities

- `shell/home-and-footer`: what the sidebar footer shows, the home screen without models, and the home suggestions.
- `chat/titles`: the language a generated chat title is written in.

### Modified Capabilities

None. `onboarding/welcome`'s "Place changes suggestions" (the first suggestion follows the place) still holds as written.

## Impact

- Webview: `shell/footer.ts`, `chat/home-view.ts`, `core/welcome.ts`, `core/i18n.ts`, `core/api.ts`, new pure `core/spend.ts` with tests, `webview/styles/app/…` for the no-model panel; `scripts/screenshot-pages.mjs`; `docs/screenshots/*.png`; `README.md`.
- Rust: `TurnRequest` gains `ui_language`; `chat/turn/engine/titles.rs` names the language in the prompt, with tests.
- No stored format, no migration, no new network call (the title request already exists). Linux, macOS and Windows alike.

## Out of scope

- Translating the provider group names that come from Rust ("Agent programs", "Built-in (on this computer)") in the model picker.
- Spend in other currencies than the US dollars prices are kept in.
- Renaming chats that already have a title.
- Data or settings migrations (none).
