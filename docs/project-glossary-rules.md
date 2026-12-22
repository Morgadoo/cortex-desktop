# Project rules

In the project's **Notebook**, select **Create the project vault** and choose a local Markdown folder or subfolder. **Rules** uses that same folder. Matching glossary lines can reach the project's selected model, as can findings when an agent calls `rules_check`. **Notes → Detach** stops glossary lookup, rule checks and decision conversion while keeping all files intact. The Library picker is independent.

In `Glossário.md` write one bullet per entry, with optional comma-separated synonyms after a pipe:

```md
- Harbour | Port, Dock: Arrival point
- Beacon: A navigation signal
```

Use a colon before the definition. Matching ignores case, compares whole words and returns at most 16 matching lines (each up to 1024 bytes) within the prompt budget. Keep the file under 256 KiB.

A note such as `Engine.md` can start with:

```yaml
---
type: Module
status: ready
owner: ["[[Ada]]", "[[People/Jo]]"]
---
```

Quote wikilinks in YAML. Property names label relations; body wikilinks use `link`. Counts include repeated and unresolved links. Target checks reject ambiguous, missing and untyped targets. Use a count rule too if a link is mandatory.

Put one rule per Markdown file in `Regras/`, for example `Regras/Owner.md`:

```md
---
kind: exactly
on: Module
relation: owner
count: 1
---
Each module has exactly one owner.
```

Other blocks (one field per line between the delimiters, with a sentence below):

| kind | fields |
| --- | --- |
| `required` | `on: Module`, `property: status` (nonempty) |
| `allowed` | `on: Module`, `property: status`, `values: [ready, draft]` (strings, if present) |
| `at_most` | `on: Module`, `relation: owner`, `count: 2` |
| `target` | `on: Module`, `relation: owner`, `target: Person` |
| `extension` | `under: src/`, `extension: rs` |
| `forbidden_dependency` | `dependency: legacy` |

Code checks cover linked repositories in approved Code folders. They skip hidden entries, symlinks, `target` and `node_modules`. Dependency checks inspect direct Cargo declarations including renamed, build, development, target and workspace dependencies. They never run Cargo. Refresh with **Check rules** after an edit. Checks are advisory. A decision copied to a rule or vision note remains in the log; withdrawing it later does not delete the copy.
