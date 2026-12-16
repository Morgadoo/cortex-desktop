# Design: i18n-whole-sentences

## Context

See proposal.md for why. Current behaviour, `master` at `17f607e`:

- `scripts/ui-strings.mjs` scans `webview/pages/app/**/*.ts` (and `pages/search.ts`) with a small literal scanner and writes every text-like string and template literal (`${…}` → `{n}`) to `catalog.json`. `scripts/check-i18n.mjs` only checks that the catalog is current.
- `core/i18n.ts` loads `{english: translation}` for the chosen language and translates text nodes and `placeholder`/`title`/`aria-label` as they appear (a `MutationObserver`), exactly or by the most specific `{n}` template (R2.13). Captured slots that are catalog words are translated too. Changing the language reloads the page.
- There is no `t()` in the code: the English text in the DOM is the key.
- Rust (`chat/ui/ui_language.rs`) ships the bundled translations and tests that each keeps the English `{n}` placeholders.

## Goals / Non-Goals

**Goals:** whole sentences everywhere the interface builds text; correct plural forms in the five bundled languages; a rule that keeps it so.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. `plural(n, { one, other }, ...args)` stays in English; the translation layer picks the form

`core/plural.ts` (layer: core, no DOM) exports `plural(n, forms, ...args)`: it picks `forms.one` or `forms.other` by English rules (`Intl.PluralRules('en')`), fills `{0}` with the count (English digits, `1,234`) and `{1}`… with `args`. The page then shows English text as today, and the catalog key is the whole English sentence.

The forms are written as an object literal `{ one: '…', other: '…' }` in the code, so a script can find each pair.

Alternatives: a `t(key)` lookup in code would mean rewriting every view; giving the helper all six categories in English would need English text for forms English does not have.

### D2. A plural expression in the translation files

A language's translation of the `other` sentence of a pair is a plural expression, a subset of ICU MessageFormat; the `one` sentence, shown only for 1, takes the same expression or a plain sentence:

```
"{0} tools": "{0, plural, one {# ferramenta} many {# de ferramentas} other {# ferramentas}}"
```

`{N, plural, …}` names the slot that holds the count (English numbering, as other placeholders); each branch is a whole sentence; `#` is the count as captured; branches may use other `{n}` slots. `core/plural.ts` parses it (`parsePlural`) and picks the branch with `Intl.PluralRules(language).select(count)`, falling back to `other`.

`core/i18n.ts` keeps a plural translation as a template whose output is chosen at match time: the captured count (digits and `,` only) decides the branch; text that is not a number takes `other`. An exact key (an English `one` sentence without `{0}`, "Opened once") resolves its plural value for the count 1.

The forms a language needs are those `Intl.PluralRules(lang).resolvedOptions().pluralCategories` lists: pt, es and fr have one, many (a million and more: "1 milhão de ficheiros") and other; de one and other; ar zero, one, two, few, many and other. The interface's `pt` is European Portuguese, so its rules are `pt-PT`'s (0 is plural); plain `pt` would follow Brazil's ("0 arquivo").

A sentence without the count's slot (an English `one` sentence such as "Added the tool server {1}") resolves the expression for 1. The `other` sentence must hold `{0}`; the check says so.

Rust's `keeps_placeholders` counts `{N, plural` as `{N}` and compares sets; when the English sentence has no `{N}` (a `one` sentence such as "Opened once"), the selector does not count.

### D3. Sentences around an element: `sentence(template, ...nodes)`

A sentence with a button or a strong word inside (`Ready for a session in {0}?`) is written as one string literal with `{0}`, and `sentence()` in `core/i18n.ts` returns the pieces of its translation (or of the English, when none) with the nodes in the slots. The text pieces go into the page already translated; they are not catalog keys, so the observer leaves them.

### D4. A list of phrases is a list of elements

The activity line (`chat/transcript.ts → groupSummary`) returns phrases, each from `plural()` ("2 searches", "1 page"), and the summary draws each in its own `<span>` with " · " between them. A separator has no letters and is never translated. Lists like this are not sentences, so their order needs no translation.

### D5. `core/clock.ts`: whole greetings and `daysAgo()`

`greeting(name)` returns one of six whole sentences ("Good morning, {0}. Ready when you are", "Good morning. Ready when you are", …). `daysAgo(at)` counts calendar days and returns "Today", "Yesterday" (capitalised: single lowercase words are not catalog text) or `plural(days, { one: '{0} day ago', other: '{0} days ago' })`; the `+` menu's recent files use it.

### D6. The rule in `check-i18n`

`scripts/i18n-source.mjs` holds the scanner moved from `ui-strings.mjs` (unchanged output) plus `concatenations(src)`. A finding needs a literal that is catalog text (as `ui-strings.mjs` decides) and one of:

| Rule | Pattern | Example |
|---|---|---|
| `plus` | the literal is an operand of `+` or the value of `+=` | `'Updated ' + time + ' ago'` |
| `suffix` | in a template, a letter right before a slot whose expression is a condition with a quoted branch of up to 3 letters (or empty) | `` `tool${n === 1 ? '' : 's'}` `` |
| `count` | the literal is the first branch of a condition on a comparison with 1 | `n === 1 ? '1 change' : …` |
| `piece` | a template with words and spaces whose slot expression is a `?:` condition with a quoted branch made only of words | `` `Delete ${one ? 'this message' : 'these'}?` `` |
| `split` | a call argument ending in a letter and a space, or starting with a space and a lowercase letter, next to another argument | `h('h1', {}, 'Ready for a session in ', button, '?')` |

Not flagged, on purpose: a default for a missing value (`${name ?? 'the agent'}`), separators and text without letters, `${a} · ${b}` joins of independent values, a condition choosing between whole sentences, class names and other code (the catalog's own code filter). The rule's reach is the catalog's: text the catalog does not list (single lowercase words such as `' items'`) is not seen.

Opt-out: `// i18n-ok: <reason>` on the line or the line above; an empty reason does not count. Used for English sent to models and for developer-only text.

`check-i18n` also reads every `{ one: …, other: … }` pair and fails when, for pt, es, fr, de or ar, a sentence has no translation, the `other` translation is not a plural expression with every form the language needs, or the `one` translation is an incomplete expression; when an `other` sentence lacks `{0}`; and when any plural expression in a translation file does not parse. It loads `core/plural.ts` itself (through esbuild's transform), so the page and the check read expressions the same way.

### D7. Tests

- `core/plural.test.ts`: English picking; `parsePlural`; categories and branches for pt, en and ar at 0, 1, 2, 5, 11 and 100.
- `core/i18n.test.ts`: a plural value through `translate()` for pt and ar; an exact `one` key; `sentence()`; "Version 2 of 3" with the real pt catalog.
- `core/clock.test.ts`: the greetings and `daysAgo()`, and their Portuguese through the catalog.
- `core/i18n-rule.test.ts`: `concatenations()` flags a sample of each rule, passes whole sentences and `plural()`, honours `i18n-ok` with a reason only. It imports `scripts/i18n-source.mjs`, typed by a small `scripts/i18n-source.d.mts`.

## Layers

`core/plural.ts` is core (no imports). `core/i18n.ts` and `core/clock.ts` stay core. Views import them from above. No command, file read, or model action is added; nothing to approve or sandbox.

## Risks / Trade-offs

- The rule is lexical: it misses text built in ways it cannot see (a variable holding a word). The known cases (the activity line's table, `searchmode` counts) are fixed by hand.
- `#` shows the count as English formats it; localised digits stay out of scope.
