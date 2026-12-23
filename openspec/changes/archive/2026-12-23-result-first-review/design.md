## Context

`artifact-panel.ts` draws the review strip and, for every type but images, `diffView` of the two versions' source. `artifact-model.ts` holds the panel's rules without window code, so they are unit-tested.

## Decisions

### D1. What opens first depends on whether the source is what the person reads

`reviewOpensOnChanges(kind)` in `artifact-model.ts` is true for `document` and `code`, and false for the rest. A document's or a code file's changed lines are the words the person asked to change. An app's, a presentation's, a sheet's or a diagram's source is not what they look at.

Alternative considered: the result first for every type. Rejected: in a long document the result does not say where the change is.

### D2. The same toggle as the history

The version history already has "Show changes". The review strip uses the same button and the same `Shown.changes` state, so there is one control to learn and no second switch. An image has no lines to compare, so its strip has no such button, as now.

### D3. The app in the review is the ordinary app frame

The result is drawn by `body()`, as outside a review: the same sandboxed frame, the same bridge and the same permissions. Nothing new runs, reads files or acts, and no approval rule changes.

## Risks / Trade-offs

A changed app starts running as soon as the review opens, where it used to start after Accept. It was already running in the message above, in the same sandbox, so this adds no access.

The change stays in the `canvas` layer of the page; no new module is added.
