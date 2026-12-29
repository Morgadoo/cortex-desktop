# Proposal: automatic-default

## Why

R13.8b (phase R13, review of 19 December §5, item 15). A new profile already starts in Automatic in Chat and in Code, but nothing says so in one way:

- The composer calls the mode "Automatic" and Settings calls the same choice "Act on its own".
- The mode's line, "Reviews actions and asks you when they are risky or unclear", does not say what runs alone and what asks. A person has to try it to find out.

## What Changes

- **One name.** Settings → "When Cortex asks first" offers the same two names as the composer.
- **A concrete line.** Automatic says that it works in the folders the person gave it, and that it asks before sending, publishing, paying or deleting for good, and when it is not sure.
- **Tests that hold the promise:** a new profile is in Automatic in both pillars, a saved choice stays, and the everyday cases on Automatic that R13.2 left for this change.

No change to what asks: that is `automatic-scope` (R13.8a) and `automatic-scope-unattended` (R13.8a2). Nobody answering is still not a yes; `chat/turn/engine/presence_tests.rs` holds that.

## Capabilities

### Modified Capabilities

- `code/pillar`: the names and the default of the mode in Chat and Code.

## Out of scope

- One preference shared by Chat and Code. They stay two, as a person may want to be asked in one only.
- What the keyboard does while an app in a chat has the focus.
- A restore point for a Code folder that is not a task (R13.8a3).
- The security reviews of R13.8a and R13.8a2, which are still open.
