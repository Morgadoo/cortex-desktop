## Why

Roadmap phase **R2 (simple and polished by default)**, from the UX audit of 17/12/2026: report U1 "Primeira vez" (U1-01, U1-04, U1-05, U1-14) and report U3 "Crítico" (U3-01, U3-07, U3-13, U3-17, U3-18). These are the blocker and the quick wins; the larger redesigns (a "Hoje" home, project tasks, a three-group Biblioteca) are decided separately.

- **U1-01 (blocker).** With Privado on and no model on the computer, the refusal card offered "Usar o modelo local", which led nowhere, and the next error was the English `NO_LOCAL` sentence.
- **U3-01.** The glass material let the text behind dialogs, menus, the Ctrl+K palette and the chat header show through. The audit ran WebKitGTK without accelerated compositing, where `backdrop-filter` is not drawn and even a 96–99% tint lets text through.
- **U3-07.** "1 ferramentas", "4 ativado", "O teu 4": counts without plural forms, and labels glued to numbers.
- **U1-14, U3-13.** "Vazio" for the bin's verb, ISO dates ("2026-12-17"), an avatar showing "Y" from "You", built-in model notes in English.
- **U1-05.** The delete dialog sent people to "Eliminados recentemente", which was hidden under the advanced options; no Undo after deleting.
- **U1-04.** Nothing showed that Privado was on until a message was refused.
- **U3-18.** The "Pronto" badge (4.29:1) and the "Em breve" card (3.83:1) were below AA.
- **U3-17.** Portuguese messages in the Arabic interface put their full stop on the wrong side.
- **Owner, 17/12:** translucent surfaces must always blur what is behind them; a picture behind the chat must not hurt reading (as Onyx's chat does); a control to switch the chat between its normal column and the full window width.

## What Changes

- The Privado card offers "Usar o modelo local" only when there is one; otherwise "Transferir <model> (<size>)" — Equilibrado's when it fits the computer, else the smallest that fits — and "Desligar o Privado". The download's progress shows in the card and the message is sent again when it ends. `NO_LOCAL`, `NOT_HERE` and `NO_CLOUD` are interface text on every path.
- The backend tells the window whether the engine draws `backdrop-filter` (`window.cortexBlur`); where it does not, every floating surface is opaque in either material (`html[data-blur="off"]`). Glass stays the default and blurs where it can. Under glass, the dialog backdrop blurs more, since a dialog cannot blur again inside it.
- With a picture behind the chat, the text column sits on a soft blurred panel of the page colour (opaque where no blur is drawn).
- A header button and Mod+Shift+E switch the chat between the normal column and the full width; the choice is remembered.
- Counts use `plural()` (pt, es, fr, de, ar forms); Ligações' tabs show the name and the count apart.
- "Esvaziar" for the bin; dates through `Intl.DateTimeFormat` in the interface language; the avatar shows the profile name's initials or a person icon; the model catalog's notes are collected into the string catalog.
- "Recently deleted" is its own basic setting in Privacy; deleting a chat or a project shows an "Anular" toast for 8 seconds.
- A "Privado" mark in the composer while Privado is on; clicking it explains it and links to Settings → Model.
- A `--success-text` token for status badges; the reserved Biblioteca card is no longer dimmed.
- Message blocks and user bubbles take `dir="auto"`.

The width control is visible in simple mode: the owner asked for it to be discoverable, and it changes nothing stored but a view preference.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui/appearance`: blur only where drawn, opaque otherwise; backdrop panel; column width; badge contrast; the person's avatar.
- `models/profiles`: the Privado refusal card and its download; the Privado mark in the composer.
- `i18n/app-content`: plurals, dates, model notes, `dir="auto"`.
- `settings/schema`: Recently deleted is basic; Undo after deleting.

## Impact

- Rust: `webview.rs` (`window.cortexBlur`), `settings/schema.rs` (new `recently-deleted`). No new command, no stored format, no network call.
- Webview: new `chat/private-card.ts`, `chat/composer/private-badge.ts`, `chat/column-width.ts`, `core/undo.ts`, `ui/user-avatar.ts`; changes in `chat/live-turn.ts`, `chat/route-reason.ts`, `theme/appearance.ts`, `static/styles/{glass,tokens}.css`, the count call sites, the delete flows, `settings/profile.ts`, `scripts/ui-strings.mjs`.
- About 90 strings in five languages; pt "Undo" becomes "Anular", as pt-PT software writes it.

## Out of scope

- The redesigns of U1/U3 (home "Hoje", project tasks, Biblioteca groups, mode names, model picker grouping).
- Locale number formatting of sizes ("2,7 GB").
- A bin for projects: a project's deletion waits out the Undo toast instead.
