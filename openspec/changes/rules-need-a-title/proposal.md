## Why

R6, report 07 (computer use, rules per app). The person can name apps where Cortex may never act, or the only ones where it may. Both are compared with the title of the window in front. Where that title is not known, a forbidden app was not recognised and the action ran. That is usual under Wayland: `xdotool` gives an empty title for a window that is not an X11 one.

The requirement "Computer use goes through a screen" says that the behaviour of computer use does not change. It was written for the move to one `Screen` interface, and this change alters that behaviour on purpose.

## What Changes

- With a rule in either list and no title for the window in front, an action is refused. The refusal says why and what the person can do.
- Settings says so under the two lists.
- Without rules nothing changes, and a screenshot never needs a title.

## Capabilities

### Modified Capabilities

- `connections/containers`: what computer use does when it has rules and no title.

## Impact

`toolkit/computer.rs` and one sentence in Settings. It holds on Linux and macOS, on the person's screen and on an agent's machine. Windows has no computer use. No new permission, no network and no data format.

Out of scope: reading the title of a Wayland window, which each desktop does in its own way; a window that comes to the front between the check and the click.
