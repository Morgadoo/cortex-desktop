# Design

## Context

See proposal.md. `TaskRun.runId` identifies a routine, unlike Activity's live `runId`. `keep_run` retains only the recent result for a conversation. `GalleryItem.agentRun` is the birth record and `chat_get_canvas` currently returns versions without their IDs. `openArtifact` can reveal an unsaved draft instead of the requested version. Today redraws rows and its parent Enter handler can intercept a child action.

## Goals / Non-Goals

Make an exact link usable with pointer or keyboard across redraws and process restarts on Linux, the only target platform for now (owner decision of 22 December); macOS and Windows checks are deferred with it. Do not create another history database, change task retention, prefetch content on Today or require advanced mode. Do not change the default open-current-version behavior for ordinary Library browsing.

## Decisions

1. **Separate routine and live IDs.** Carry a distinct routine key from the matching task result on the window's Activity model. Use it for Report and for explicit expansion on Today. Do not silently use the first invocation from the gallery, model settings or live record. The agent page needs earlier invocations too: group durable references by agent, task and invocation using a single local metadata pass for the displayed chats in the Rust automation layer, sharing R6.20a's consistency rules. Keep manual chat artifacts separate. Do not query all manifests once per row.
2. **Resolve at activation.** Use `list_run_outputs` for the selected run and recheck the expected artifact/version pair, chat and report role. Return only eligible labels and kinds for summaries, without file contents, excerpts, paths or private metadata. The commands layer only forwards local reads. Preserve the existing classification and conversation checks; private summaries lead to the chat without listing files. The lookup answers `private`, apart from `unavailable`, when the run's chat or report is private: the window opens the chat and says where the result is, because calling it missing would be false. No model action, shell, new filesystem grant, remote service or new approval is involved.
3. **Match by version ID in the loaded canvas.** Have the toolkit layer include each stored version's ID on the canvas wire type. The window canvas layer finds that ID in the same response it displays, rejecting absent/duplicate IDs or an unsaved draft of the same document (another document keeps its own tab and draft) rather than reading a stale index, switching to the head or discarding edits. Keep the existing calendar index path working. Check the visit again after asynchronous reads so leaving a page cancels pending navigation.
4. **Use native sibling controls.** In the window pages layer share an output strip and pure result model. Keep Report as the row action. On Today the disclosure is a sibling of the row, not inside it, so no Enter or click reaches the row, and it stays in place with the same label when open; a run whose only output is its report says so. Use subtype, not document type. Use stable order and visible translated ordinals for duplicate names. Keep the original four-item compact agent bar; what the chat holds besides the recorded runs has a bar of its own, without a guessed report or private titles, and a run that ends while the page is open appears on it. Avoid nested buttons and guard Enter on the parent. Store expanded identity and return target in memory per history entry, as Chats does, not by page name or DOM position. Rebuild on Back and focus only the matching button; if missing, focus the surviving disclosure or row. Never steal focus after the person moves it.

## Risks / Trade-offs

- Delayed publication or missing older evidence → a local, retryable unavailable state, no unfiltered gallery fallback.
- Renamed agent, same title or shared chat → match all identities before rendering or opening; keep the latest task summary distinct from older agent history.
- Re-rendering or Back before a read completes → test stale responses, repeated visits and focus recovery. Store only UI keys, not labels or contents.
- Platform-specific focus behavior → use native controls and prove the path on private Linux WebKitGTK. macOS and Windows interactions stay untested until those platforms return to the plan.
