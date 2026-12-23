## Context

Chat already loads Markdown skills. Attachment digests sample pictures but return untimed speech. Notes uses a picker-approved vault.

## Goals / Non-Goals

Provide timed evidence across Linux, macOS and Windows without a new setting, downloaded executable or cloud fallback.

## Decisions

Embed the folder in automation (layer 2). Route a dedicated tool through turn approval before network access. In multimedia (layer 1), run installed binaries with fixed arguments, isolated temporary output and no shell. Prefer caption cues, then time bounded audio chunks with the built-in speech service. Keep the note in Markdown for the existing Notes editor.

## Risks / Trade-offs

Caption availability varies. Report missing dependencies and partial coverage. Chunk times indicate the start of an interval, not exact word alignment.
