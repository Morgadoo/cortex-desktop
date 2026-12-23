## Context

The vault already parses YAML and resolves links. This checkout keeps a per-folder JSON cache and the picker opens a Library session. The plan still lists project attachment (R8.36) as pending. The project prompt already filters decisions and budgets context.

## Goals / Non-Goals

Use the same deterministic snapshot for UI and agent checks on Linux, macOS and Windows. Keep Markdown authoritative. No general query language, hooks, model-generated enforcement or new network calls.

## Decisions

- In the grounding layer bind a native picker approval to a project, with detach. Never infer consent from the current Library session. Resolve code only from approved linked repositories. Reject traversal, hidden paths and symlinks. Rules supply relative filters, never filesystem roots.
- In cortex-vault parse `- Harbour | Port, Dock: Arrival point` in `Glossário.md`. Match whole terms and aliases case-insensitively. In the turn layer pass bounded matches as quoted reference data through project context, respecting privacy and active decision priority.
- Add SQLite graph tables beside the existing cache in private storage. Rebuild transactionally from the refreshed vault for explicit checks to avoid stale target resolution. Nodes carry relative path, `type` and properties; edges carry source, property name and resolved target. `owner: "[[Ada]]"` names an edge; lists support multiple targets. Body wikilinks use `link`. Preserve unresolved and ambiguous links for diagnostics.
- In cortex-vault validate a closed YAML schema. For example `kind: exactly`, `on: Module`, `relation: owner`, `count: 1` precede the sentence “Each module has one owner.” Other kinds cover maximum counts, required properties, allowed values, target types, allowed extensions beneath a prefix and forbidden direct Cargo dependencies. Parse manifest keys locally without executing code. Sort findings by rule, subject and reason.
- The command layer and read-only turn tool call the same grounding function. The webview pages layer keeps the decisions route and displays translated findings. Only an explicit user confirmation may create a new note using checked, exclusive vault writes. Recheck active status and validate the reviewed draft before writing.

## Risks / Trade-offs

- Large vault refreshes → run checks off the UI thread and read only the glossary for prompt matching.
- Incomplete scans or malformed rules → surface diagnostics separately from a successful empty result.
- A copied decision can outlive withdrawal → show the destination before confirmation and preserve the original decision log.
