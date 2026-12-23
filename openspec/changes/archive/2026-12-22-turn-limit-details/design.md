# Design

## Context

The engine saves a limit marker and a translated notice. The task persists the reason, but the window recorder infers success from a normal stream ending. On a second launch the old process is outside the new window. A Linux reproduction found an `app` / `chat` / `done` registry record for the conversation of a cost-stopped Code task. Activity appended that record to Ended alongside the task in Needs you. The recorder chooses the kind from the request's working directory, not task membership.

## Goals / Non-Goals

**Goals:** Preserve the actual attempt's outcome across processes, show one actionable task, and keep historical values separate from the current Continue preview. See the `code/tasks` and `agents/run-budget` deltas.

**Non-Goals:** No new history store, registry cleanup policy, pricing change, new control or extra model interaction. Do not infer the meaning of older records from their localized text.

## Decisions

1. Use the existing recorder ID and conversation ID. Pass the reason from the turn that finished, before releasing the slot, rather than loading a conversation a later attempt can already have changed. Carry the optional attempt reference in the task's last result. Record the limit as a stopped outcome, not a successful stream ending. Keep actual errors, cancellations and unverified outcomes distinct. A missing recorder must not prevent the task from stopping.
2. Keep storage types independent of the window. Task data lives in layer 1 (`toolkit/code`); layer 2 (`turn` and `automation/live_runs`) supplies the outcome and identifiers. Use optional fields with defaults and regenerate bindings. Do not send the resume key to the registry or use it for identity. There is no new layer, IPC command or dependency.
3. In the shared Activity model, represent the exact ended app attempt already represented by the stopped task once. Match the attempt ID, origin and conversation, not the title, PID, time proximity or assumed `code` kind. Do not hide a distinct attempt or an outside approval. Keep the registry intact; when the latest task attempt changes, an older limited attempt remains stopped, not completed. This respects the outside-run history requirement without treating a window restart as a separate success.
4. Share a reason label across the task badge, board, Activity and Today. Follow the specific actionable-stop requirement: a limit needs a decision; a failure is Interrupted. The older vocabulary limited Needs you to approvals and answers, which conflicts with the actionable-stop requirement and the current behavior. Update the count wording too. Keep historical values in the saved notice and the current limits in the existing preview, rather than adding a second card. On a monthly stop format the starting allowance and spend from the turn budget, preserving the estimate marker. Never derive them from today's balance.
5. Apply on Linux, macOS and Windows. Use a disposable Git repository and local synthetic model on an isolated Linux display and session bus for the restart journey. Exercise the normal app controls without real credentials, remote execution or host writes. Continue remains an explicit action subject to existing validation, approval, sandbox and budget checks.

## Risks / Trade-offs

- Missing identity in old profiles → keep independent records rather than silently discard unrelated history. No migration or retroactive certainty.
- A queued turn can start quickly → test identity capture across two attempts and stale or repeated Continue requests.
- Sensitive data in overview rows → expose only the reason for a limit, with no request text, keys, local paths or confidential titles.
- A model may issue several requests per turn → count admitted attempts, not raw HTTP calls, and verify no automatic resumption while stopped.
