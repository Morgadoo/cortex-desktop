# Design: all-models-list

## Context

See proposal.md for why. Current behaviour, `master` at `ee42746`:

- `webview/pages/app/chat/composer/pickers.ts` `openModelPicker` → `renderAll` (only with `showAdvanced` on) groups `state.models` by `providerLabel`, skips the three profiles, filters by a search over `name id providerLabel`, and draws one `menu-item model-item` per model with `m.name`, a "reasoning" tag and a check on `state.model`.
- `state.models` is `ModelView[]` (`reference`, `vendor`, `providerLabel`, `id`, `name`, `reasoning`, …) from `chat_list_models`. For catalogue models `name` is the catalogue's display name (`"Claude Haiku 4.5 (latest)"`, `"GPT-4o (2024-08-06)"`); for ids the catalogue does not know (a gateway's custom ids), `name` is the id itself.
- The rig catalogue lists dated snapshots and aliases as separate models: OpenAI `gpt-4.1` and `gpt-4.1-2025-04-14`, `gpt-4o` and `gpt-4o-2024-08-06`, `gpt-4o-2024-11-20`; Anthropic `claude-haiku-4-5` and `claude-haiku-4-5-20251001`; Mistral `mistral-large-2512` and `mistral-large-latest`. `catalog_models` sorts by name and then `dedup_by` id, which only removes adjacent duplicates.

## Goals / Non-Goals

**Goals:** one row per model and provider; dated versions and `-latest` aliases under their base model; readable names; the model in use first; all of it testable without the window.

**Non-Goals:** favourites, recents, provider renaming, the bar label (proposal, Out of scope); no backend change.

## Decisions

### D1. A pure module in `core/`

New `webview/pages/app/core/model-list.ts` (layer `pages/app/core/`, imports only the generated `ModelView` type and `profileOf` from `core/profiles.ts`). It exports:

```ts
export interface ModelRow { title: string; primary: ModelView; versions: ModelView[]; open: boolean; }
export interface ModelGroup { label: string; rows: ModelRow[]; }
export function versionOf(id: string): { base: string; stamp: string | null }   // stamp: 'latest' | 'YYYYMMDD' | null
export function readableName(model: ModelView): string
export function modelGroups(models: ModelView[], active: string | null, query: string): ModelGroup[]
```

The picker calls `modelGroups(state.models, state.model, search.value)` and draws it. Everything that decides what is listed is in `modelGroups`, so `core/model-list.test.ts` covers it with plain data.

*Rejected:* doing it in the backend (`providers::models`). The full list is the only place that folds; agents' and settings' selects need every exact reference, and the backend listing would have to carry a nested shape for one menu.

### D2. Duplicates: by reference

Models are deduplicated by `reference`, compared case-insensitively, keeping the first. The profiles (`profile/…`) are skipped as before. The same model id through two providers keeps two rows, in their two groups: they are billed and routed differently.

### D3. Versions: a suffix grammar on the id

`versionOf(id)` looks at the last path segment of the id (OpenRouter ids hold `/`) and strips one suffix:

- `-latest` → stamp `latest`;
- `-YYYY-MM-DD` and `-YYYYMMDD` (year 2000–2099, valid month and day) → stamp `YYYYMMDD`;
- `-YYMM` (year 23–39, month 01–12; Mistral's `2512`, `2604`) → stamp `20YYMM00`.

Anything else (`-4-5`, `-8b`, `-0-8`, `-1017`, Ollama's `:latest`) is part of the base. Models of the same provider group with the same lower-cased base form one row. The row's `primary` is the undated id when present (it is the provider's alias for the newest), else the `-latest` alias, else the highest stamp; `versions` are the others, newest stamp first. `open` is true when the active model or, with a query, the only match is one of the `versions`.

### D4. Readable names

`readableName(model)`:

1. When `name` differs from `id` (the catalogue named it), use `name` without a trailing ` (latest)` or ` (YYYY-MM-DD)`.
2. Else build it from the base id: split on `-`, `_` and spaces; known brands get their casing (`claude` → Claude, `gpt` → GPT, `llama` → Llama, `qwen` → Qwen, `deepseek` → DeepSeek, `glm` → GLM, `gemini` → Gemini, `mistral` → Mistral, `gemma` → Gemma, `phi` → Phi, `grok` → Grok); runs of short number parts join with `.` (`5-5` → `5.5`); `gpt` joins the next part with `-` (`GPT-5`, `GPT-4o`); size parts (`8b`, `a22b`, `70b`) become upper case; OpenAI's o-series (`o3`, `o4`) stays lower case; `mini` and `nano` stay lower case ("GPT-5 mini", the task's own example); other words are capitalised.

A row's `title` is the readable name of its `primary`. Version rows show the exact id (they are the advanced detail), and the primary row has the id as its tooltip.

### D5. Order

Groups keep the order of the listing, except the group holding the active model comes first. Rows in a group are sorted by title with numeric collation (`localeCompare(…, { numeric: true })`, English, so the order does not change with the interface language), except the row holding the active model comes first.

### D6. Drawing

`renderAll` draws per group a `menu-heading`, then per row the existing `menu-item model-item` button for `primary` (title, "reasoning" tag, check when active), and when the row has versions, a small `menu-item model-versions-toggle` "Other versions (n)" with a chevron and `aria-expanded`, followed (when open) by an indented `model-version` button per version. Opening keeps the popover's bottom edge in place (`reposition`, as today). The chevron and indentation use existing tokens, so light and dark need no new colours.

### Strings

New: "Other versions ({0})". Translated in pt (with "tu" where it applies; "Outras versões ({0})"), es, fr, de, ar.

### Safety

No command runs, no file is read, no model acts, and nothing leaves the computer: the change only reorders data the window already has.

### Platforms

Linux, macOS and Windows alike: pure TypeScript and CSS, nothing platform-specific.

## Risks / Trade-offs

- A provider could use a four-digit suffix that is not a date (`-2048` context size). The `YYMM` rule only accepts years 23–39 and months 01–12, and folding only joins ids of the same provider with the same base, so the worst case is a model hidden one click away under its sibling, still pickable and searchable.
- Built names can differ from a vendor's official casing for families not in the brand table; the exact id stays visible in the tooltip and search.
