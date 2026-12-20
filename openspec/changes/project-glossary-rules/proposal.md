## Why

R8.38 (owner's vision §3, report 10 §3.4): project chats need a shared vocabulary, and people need repeatable checks for facts and code conventions recorded in notes.

## What Changes

- Match terms and synonyms in `Glossário.md` against a project turn and supply relevant entries within its context budget.
- Index typed Markdown notes and relations in SQLite and check them against plain-language rules with machine-readable front matter in `Regras/`.
- Expose one local checker through `rules_check` and a Rules tab. Keep Decisions as a section with an explicit conversion action for each active decision.
- Allow explicit project folder selection where no vault attachment exists. Defer general vault search, kernel hooks (R8.39), inference, permissions rules and RDF export.

## Capabilities

### New Capabilities

- `projects/knowledge-rules`: project glossary, typed graph, scoped checks and decision conversion.

### Modified Capabilities

- `projects/project-page`: rename the tab and retain the decision log and navigation.

## Impact

Extend cortex-vault, project context, tool dispatch, IPC, the project page and five translations on Linux, macOS and Windows. The current vault cache is JSON; the graph needs SQLite storage alongside it. No network service or automatic note writes.
