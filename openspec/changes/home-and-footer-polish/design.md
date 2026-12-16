# Design: home-and-footer-polish

## Context

On `feat/code-entry-visibility` (R2.6 and R2.18 merged, R2.7 on top):

- `shell/footer.ts → renderFooter()` draws the account button: initials, `state.instructions.name || 'You'`, and `model.providerLabel` of `state.model` or "No provider yet". The provider labels of Rust-made groups are not in the string catalog ("Agent programs" from `chat/models/agent_cli.rs`), and a model profile's group is "Profiles" (`chat/models/profiles.rs`). The menu it opens already shows this month's usage from `chat_usage_month`, which reads every stored conversation.
- `ConversationSummary` (in `state.conversations`, archived ones included) carries `cost` and `updatedAt`; `chat_usage_month` sums exactly these for the current month.
- `chat/home-view.ts`: with `state.models.length === 0` the composer stays and a `.composer-banner` says "Add an API key or a local server to start chatting" with "Add provider". `SUGGESTIONS` has four default and five "more" items behind "Discover more"; `homeSuggestions()` puts `PLACE_SUGGESTION[place]` (`core/welcome.ts`) first, so a known place makes five.
- `pages/welcome.ts → openWelcome(from)` opens the welcome at any step; `'service'` is its second.
- Titles: `chat/turn/engine/titles.rs → name_conversation()` asks the chat's model for a title "in the message's language". The window knows the interface language (`core/i18n.ts`: `start()` sets `document.documentElement.lang`); Rust does not.
- `scripts/screenshot-pages.mjs` needs Playwright, which is not installed here (it is deliberately not a dependency), and its views still click "Context", "Apps" and the old mode tabs.

## Goals / Non-Goals

**Goals:** Q7, Q9, Q10, Q11, Q12 (check), Q14 with no new IPC command and no new stored data.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. The footer's spend comes from the chat list

New pure module `core/spend.ts` (layer: core, no DOM): `monthCost(chats, now)` sums `cost` over the chats updated in `now`'s month (the rule of `chat_usage_month`), and `spendLine(cost)` returns `"$X.XX this month"` when the sum is above zero, else `null`. Zero means "no spend known": local models and models without a price cost 0, and showing "$0.00" would read as a fact. The string reuses the catalog's whole-sentence template `${0} this month` (already in five languages), so it meets R2.18's whole-sentence rule.

Why not `chat_usage_month`: the footer is drawn on every sidebar redraw; that command reads every conversation file. The summaries are in memory and are reloaded after each turn, so the line stays current for free.

The footer button then shows initials, the name ("You" when none) and the spend line or nothing; the provider label is gone, which also removes "Agent programs" and "Profiles" from it. The menu keeps its usage gauge.

### D2. No models: a set-up panel in place of the composer

`HomeView.build()` with no models (and not an agent's home) draws `.home-setup`: an icon, the heading "Choose a service to start", the line "Cortex needs a model to answer: a service you have a key for, or one that runs on this computer.", a primary button "Set up a model" → `openWelcome('service')`, and a link button "Open Settings → Model" → `openSettings('model', 'providers-and-api-keys')`. The composer and suggestions are not drawn (nothing could answer them). The existing `update()` already rebuilds the view when models appear, so finishing the welcome brings the composer back.

The welcome's service step is chosen over Settings because it checks a key before saving it and offers "On this computer"; Settings stays one click away for local servers and providers the welcome does not list. `scripts/check-layers.py` covers the Rust chat engine only; in the window `chat/home-view.ts` already imports from `pages/`, and `scripts/check-import-cycles.mjs` (run by `npm run lint`) guards against a cycle through `pages/welcome.ts`.

### D3. Four suggestions, chosen in `core/welcome.ts`

`homeSuggestions(place)` moves to `core/welcome.ts` as a pure function returning exactly four `{ icon, text }`: the default four are the welcome's three place suggestions ("Plan a week of simple dinners", "Draft a clear email to my team about a delay", "Make a study plan for my next exam") and "Explain a concept like I am new to it". With a place, its suggestion comes first and the other three follow in order. All four are everyday tasks and already translated. "Create an image" (needs an image model), "Set up and discover…" and "Connect your apps…" (a second entry to Ligações, report 04 §1) leave the home; the "more" items and "Discover more" go. A test pins: four items, no duplicates, the place's first.

### D4. Titles in the interface language

- `core/i18n.ts` exports `interfaceLanguage()`: `document.documentElement.lang` as set by `start()`, else `'en'`.
- `core/api.ts → send` adds `uiLanguage: interfaceLanguage()` to every request, so every caller (home, chat, compare, regenerate) carries it.
- `TurnRequest` gains `#[serde(default)] ui_language: Option<String>`; `name_unless` passes it to `name_conversation`.
- `titles.rs → title_language(code)` maps the interface codes Cortex offers (`en`, `pt`, `es`, `fr`, `de`, `it`, `nl`, `pl`, `ja`, `zh`, `ar`, `he`) to English language names ("European Portuguese" for `pt`, as the app's Portuguese is European); the prompt says "in {language}" when known and keeps "in the message's language" otherwise (no code, or a code without a name). Unit tests cover the mapping and the prompt.

Headless runs (agents, schedules, the CLI) build `TurnRequest` without a language and keep today's behaviour.

### D5. Screenshots

Playwright is not installed here (it is deliberately not a dependency), so `scripts/screenshot-pages.mjs` cannot run; its views are updated to the pillar navigation so it works again where Playwright is installed. The README's images are taken on the virtual display instead, from a fresh test HOME (sample name "Alex Doe", sample chats, the ready-made Researcher agent), dark theme, English, cropped to the 1280×840 window:

- `home.png` (new) replaces `app-panel.png`: in a test HOME the keychain is out of reach (no session bus), so the artifact store stays locked and a mini app cannot be built there; the home screen shows this change's footer and suggestions instead.
- `sources-panel.png` and `agent-page.png` are taken again.

### Layers, approval and platforms

`core/spend.ts` is core (pure). The title change adds no tool and no model call: the title request already exists and only its prompt changes. Nothing runs commands or reads files. Linux, macOS and Windows alike.

## Risks / Trade-offs

- A user who writes in a language other than the interface's gets titles in the interface's: that is Q11's intent (one language in the sidebar).
- Spend excludes chats deleted this month (the summaries no longer exist), as `chat_usage_month` already does.
