# Design

## Context

See proposal.md. `TaskRun.runId` identifies a routine, unlike Activity's live `runId`. `keep_run` retains only the recent result for a conversation. `GalleryItem.agentRun` is the birth record and `chat_get_canvas` currently returns versions without their IDs. `openArtifact` can reveal an unsaved draft instead of the requested version. Today redraws rows and its parent Enter handler can intercept a child action.

## Goals / Non-Goals

Make an exact link usable with pointer or keyboard across redraws and process restarts on Linux, macOS and Windows. Do not create another history database, change task retention, prefetch content on Today or require advanced mode. Do not change the default open-current-version behavior for ordinary Library browsing.

## Decisions

1. **Separate routine and live IDs.** Carry a distinct routine key from the matching task result on the window's Activity model. Use it for Report and for explicit expansion on Today. Do not silently use the first invocation from the gallery, model settings or live record. The agent page needs earlier invocations too: group durable references by agent, task and invocation using a single local metadata pass for the displayed chats in the Rust automation layer, sharing R6.20a's consistency rules. Keep manual chat artifacts separate. Do not query all manifests once per row.
2. **Resolve at activation.** Use `list_run_outputs` for the selected run and recheck the expected artifact/version pair, chat and report role. Return only eligible labels and kinds for summaries, without file contents, excerpts, paths or private metadata. The commands layer only forwards local reads. Preserve the existing classification and conversation checks; private summaries lead to the chat without listing files. No model action, shell, new filesystem grant, remote service or new approval is involved.
3. **Match by version ID in the loaded canvas.** Have the toolkit layer include each stored version's ID on the canvas wire type. The window canvas layer finds that ID in the same response it displays, rejecting absent/duplicate IDs or an unsaved draft rather than reading a stale index, switching to the head or discarding edits. Keep the existing calendar index path working. Check the visit again after asynchronous reads so leaving a page cancels pending navigation.
4. **Use native sibling controls.** In the window pages layer share an output strip and pure result model. Keep Report as the row action; More reveals results in place. Use subtype, not document type. Use stable order and visible translated ordinals for duplicate names. Keep the original four-item compact agent bar. Avoid nested buttons and guard Enter on the parent. Store expanded identity and return target in memory per history entry, as Chats does, not by page name or DOM position. Rebuild on Back and focus only the matching button; if missing, focus the surviving disclosure or row. Never steal focus after the person moves it.

## Risks / Trade-offs

- Delayed publication or missing older evidence → a local, retryable unavailable state, no unfiltered gallery fallback.
- Renamed agent, same title or shared chat → match all identities before rendering or opening; keep the latest task summary distinct from older agent history.
- Re-rendering or Back before a read completes → test stale responses, repeated visits and focus recovery. Store only UI keys, not labels or contents.
- Platform-specific focus behavior → use native controls, prove the path on private Linux WebKitGTK and identify any untested macOS/Windows interactions separately from compile checks.
