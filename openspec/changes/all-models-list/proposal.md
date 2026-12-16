# Proposal: all-models-list

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.5. Report 04 §6.1 Q8 ("Seletor de modelo: remover duplicados e esconder versões datadas sob 'versões antigas'; mostrar o nome legível") and report 03 §5 item 11 ("Lista longa e bruta do gateway, duplicados, ativo não está no topo").

R2.4 (`model-profiles-picker`) put the three profiles first and moved the full list behind "Ver todos os modelos", shown only with "Mostrar opções avançadas" on. That list is still the raw listing: the same model can appear twice, every dated snapshot (`gpt-4o-2024-08-06`, `claude-haiku-4-5-20251001`, `mistral-large-2512`) and every `-latest` alias has its own row next to the model it pins, a gateway's own ids are shown as typed (`claude-sonnet-5-5`), and the model in use can sit anywhere in a long list.

## What Changes

- **No duplicates.** A model listed more than once through the same provider (the same reference) is shown once.
- **Dated versions folded.** Ids that differ only by a date suffix (`-2025-04-14`, `-20250514`, `-2512`) or a `-latest` alias form one row for the base model. The row shows the newest (the undated id, else the `-latest` alias, else the newest date); the others are behind an "Other versions (n)" expander under it, and each can still be picked.
- **A readable name.** Each row shows a name a person reads: the catalogue's display name without "(latest)" or a date in brackets, and for ids the catalogue does not know (a gateway's), a name built from the id: `claude-sonnet-5-5` → "Claude Sonnet 5.5", `gpt-5-mini` → "GPT-5 mini", `qwen3-235b-a22b` → "Qwen3 235B A22B". The exact id stays in the row's tooltip and in the versions.
- **The active model at the top.** The provider group of the model in use comes first and its row is the first of that group; when the model in use is an older version, its row's versions start open.
- **Search** matches the readable name, every id of a row and the provider; a row that matches only through an older version opens its versions.
- The folding and naming live in a pure module with unit tests; the picker only draws what it returns.

## Capabilities

### New Capabilities

- `models/all-models`: what "Ver todos os modelos" lists and how: one row per model, dated versions folded, readable names, the active model first, search.

### Modified Capabilities

None. (`models/profiles`, from R2.4, still says the full list is shown only with advanced options on; that does not change.)

## Impact

- New `webview/pages/app/core/model-list.ts` (pure: dedup, folding, names, order, search) and `core/model-list.test.ts`.
- `webview/pages/app/chat/composer/pickers.ts` (`renderAll` draws the folded list), `webview/styles/app/ui/menus-dialogs.css` (version rows, expander), translations of the new strings in five languages.
- No backend change, no stored data, no network call. Same on Linux, macOS and Windows.

## Out of scope

- "Favoritos/Recentes" at the top of the list and renaming the provider group to the name the user gave the provider ("Gateway"), from report 03 §5 item 11: they need stored favourites and a provider name the settings do not have yet.
- The readable name on the composer bar for a pinned model (Q8's last part, `composer.ts`): the bar shows a profile by default since R2.4; a pinned model's bar label can use the same helper in a later package.
- Prices, a cost column, filters and model comparison changes (04 §4.2).
- Folding across providers (the same model through two providers stays two rows, one per provider), and folding Ollama tags (`qwen3:8b`, `qwen3:latest`), which can be different models.
- Migrations: nothing is stored.
