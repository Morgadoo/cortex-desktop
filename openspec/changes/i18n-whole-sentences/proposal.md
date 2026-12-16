# Proposal: i18n-whole-sentences

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.18. Report 04 M7 ("i18n sem concatenação (frases inteiras com `{0}`) e regra no linter") and report 04 §1 item 6, report 03 §5 item 22 ("1 ferramentas", "3 ativado": use `Intl.PluralRules` and string tests), and the T2 gate of the implementation plan ("Frases inteiras com `{0}`, sem concatenação (regra automática a partir de `R2.18`)").

The interface is translated in the page: `core/i18n.ts` swaps each text node and attribute that matches the catalog (`src-tauri/i18n/catalog.json`), exactly or as a `{0}` template. Text the code builds from pieces escapes it or comes out wrong:

- a sentence joined with `+` (`'Updated ' + time + ' ago'`) or split across elements (`'Ready for a session in '`, a button, `'?'`) never matches a whole catalog entry, so it stays in English or is translated piece by piece in English word order;
- a plural picked the English way (`n === 1 ? 'tool' : 'tools'`, `` `tool${n === 1 ? '' : 's'}` ``) gives "1 ferramentas" when the pieces are translated separately, and cannot express French (0 is singular) or Arabic (six forms: zero, one, two, few, many, other);
- the activity line of an answer ("2 searches · 1 page", R2.3) is one text node built from counted words, so no template matches it;
- the greeting (`${part}, ${name}. Ready when you are`) fixes the English word order.

Nothing stops new code from doing the same.

## What Changes

- **Plural helper**: `plural(n, { one, other })` in `core/plural.ts` picks the English sentence and fills in the count; each language's translation of the pair is one plural expression (`{0, plural, one {…} few {…} other {…}}`, the ICU MessageFormat subset) whose branch the page picks with `Intl.PluralRules` for that language.
- **Whole sentences**: every sentence built from pieces becomes one catalog entry with `{0}` slots; a sentence with an element inside (a button) is split from its translated template by `sentence()` in `core/i18n.ts`; a list of phrases (the activity line) is drawn as separate elements, one phrase each.
- **Times and counts**: `core/clock.ts` gets whole greetings per part of the day and `daysAgo()` (today, yesterday, `{0} days ago`) through `plural()`.
- **Checker rule**: `npm run check:i18n` fails on interface text built from pieces: a text literal joined with `+`, a word ending picked by a condition, a text literal picked by comparing a count with 1, a sentence template inserting words picked by a condition, and a sentence split across call arguments. A line can opt out with `// i18n-ok: <reason>`. It also fails when a language's translation of a plural pair is not a plural expression with every form the language needs.
- Every violation the rule finds today is fixed, including "1 ferramenta"/"ferramentas", the activity line, "Version N of M" (kept by a test) and the greeting.
- New and changed sentences translated in pt (tu), es, fr, de and ar with each language's plural forms.

## Capabilities

### New Capabilities

- `settings/interface-language`: how interface text is written so every shown language can translate it (whole sentences, plural forms by language), and the check that enforces it.

### Modified Capabilities

None.

## Impact

- Webview: new `core/plural.ts` (with tests); `core/i18n.ts` (plural expressions, `sentence()`); `core/clock.ts`; the files the rule flags (chat, canvas, pages, settings; in `shell/` only string fixes, to stay out of R2.6's way).
- Scripts: new `scripts/i18n-source.mjs` (the source scanner, moved out of `ui-strings.mjs`, and the rule); `scripts/check-i18n.mjs` runs the rule and the plural check.
- Rust: `chat/ui/ui_language.rs → keeps_placeholders` understands a plural expression's selector (the bundled-translations test).
- `src-tauri/i18n/{catalog,pt,es,fr,de,ar}.json`.
- No stored format, no network call. Linux, macOS and Windows alike (WebKitGTK, WKWebView and WebView2 all have `Intl.PluralRules`).

## Out of scope

- Number and date formatting by language (digits, separators); counts keep today's formatting.
- Gender agreement beyond what whole sentences give ("O teu 4"-style ordinals); report 03 §5 item 22's other examples ("Todos os Segunda-feira", "Crie um … competência") are fixed only where the rule flags their code.
- English text sent to models (prompts) is not interface text; such lines are marked `i18n-ok` rather than rewritten.
- The model-made translations of other languages (`chat/ui-translations/`) keep plain sentences; a plain value still works, without plural forms.
- Data or settings migrations (none needed).
