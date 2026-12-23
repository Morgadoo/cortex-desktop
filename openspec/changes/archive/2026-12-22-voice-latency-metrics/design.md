## Context

R7.1 starts its timer at pause confirmation. The detector already counts frames since speech. Playback starts asynchronously, sometimes before a tool returns.

## Goals / Non-Goals

Measure the current pipeline across desktop platforms. Do not infer future route or delegate stages.

## Decisions

Use the webview voice layer and one monotonic clock. Pass elapsed silence from VAD. Record first events within each turn; keep only valid numeric differences from the latest 100 successful turns in memory. Invalidate interrupted turns and pending callbacks on reset. Use nearest-rank percentiles. Render a collapsed disclosure in the settings layer. No commands, file access or model actions.

## Risks / Trade-offs

Speech end is frame-based and playback reflects the engine callback. A spoken tool acknowledgement counts as first sound. Missing engine events leave gaps.
