## 1. Vault formats and checker

- [x] 1.1 Document glossary and typed note examples and test synonym boundaries, aliases and malformed entries in cortex-vault.
- [x] 1.2 Add SQLite nodes and typed edges and test edits, deletions, ambiguous links and isolation across vaults.
- [x] 1.3 Document rule blocks and test required fields, both cardinalities, values, target types, extension and Cargo dependency checks, invalid input and stable ordering.

## 2. Project integration

- [x] 2.1 Bind an approved folder to the project and test detach, symlink rejection and project context privacy and budget limits.
- [x] 2.2 Register the read-only tool and command and test equivalent results and denial outside the project.
- [x] 2.3 Implement explicit decision conversion and test inactive decisions, cancellation, invalid rules and exclusive creation.

## 3. Rules page

- [x] 3.1 Preserve citations and log actions, add the findings list and conversion choice, and test navigation and empty, error and success states.

  Walked in the debug build on Linux on 2026-12-23: a project without a vault (empty page, check
  that says it failed), no violations, a broken rule listed with note, rule and reason, Cancel
  writing nothing, vision note, refused and accepted rule, a replaced decision keeping its
  history, Back and Forward. Citations are covered by `project-citations.test.ts`.
- [x] 3.2 Regenerate IPC and UI catalogs, translate into pt, es, fr, de and ar, and verify generated files and i18n on the shared Linux, macOS and Windows code path.
- [x] 3.3 Record R8.38 progress and deferred R8.39 hooks in the plan and track log; verify with the plan measurement script.

## 4. Verification

- [x] 4.1 Run strict OpenSpec validation, the requested workspace and webview suites and CONTRIBUTING.md Before you push checks; record results in the uncommitted report.
