## Context

R8.1 removed the shaders. The shared webview now has motion levels, glass contrast floors and a preferences helper.

## Goals / Non-Goals

Support Linux, macOS and Windows with local WebGL 1 and CSS. Keep voice playback and other R8.1 decisions unchanged.

## Decisions

- Keep both renderers in the webview theme layer. Drive voice through phase and level setters; tool activity comes from the live turn. Fall back to the existing button when motion or WebGL prevents rendering.
- Use a new device flag via core/prefs and a static tile preview. This keeps old settings inert and avoids starting WebGL in Settings. Preserve one canvas across views and cancel frames on blur or hide.

## Risks / Trade-offs

Moving pixels invalidate contrast samples. Use conservative glass bounds instead of reading back frames. Release contexts on teardown and exclude shader modules from translation scanning.
