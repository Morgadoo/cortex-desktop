## Context

Tauri owns the decorated main window. The webview has page headers and sidebar controls, with no custom window title bar. About uses the raw version also needed by release notes.

## Goals / Non-Goals

Share one exact label on all three platforms. Preserve raw version consumers, window controls, glass surfaces and drag behaviour.

## Decisions

Use the release workflow's `GITHUB_REF` tag prefix. Other builds query local Git at compile time for the short HEAD and working tree status. Only a hex revision and dirty marker reach the application. No shell, network, model action or run-time repository access is needed.

Format once in the Tauri host and pass the JSON-encoded label through the existing initialization script. About uses the small muted style and allows selection. Product name, SemVer, `dev`, hash and `*` are invariant build identifiers across locales.

## Risks / Trade-offs

Cargo caches build scripts; refresh metadata on rebuilds even when only Git state changes. Missing metadata falls back to the version alone.
