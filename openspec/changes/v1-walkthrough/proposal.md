## Why

Roadmap row V1.4 (phase R12, personal version 1) asks for a walk by a person with no technical
guidance, on a new profile, in European Portuguese and simple mode, before the version is called
ready. The earlier walk used test models. This one uses a release build and a real model.

## What Changes

The walk is in `script.md` and its result in `walkthrough.md`. Small fixes that came out of it:

- The line under an answer says the search only looked in Wikipedia, not that only Wikipedia was used.
- The privacy summary names Wikipedia, and names a compatible server by its address.
- The welcome does not choose a model made for writing code.
- A routine is said to be on the Routines page.
- A finished block of writing is headed as text.
- An attachment's chip names the model, without the media type; the line count of an attached
  file is translated.

## Capabilities

### New Capabilities

- `first-days`: what a person is told in their first two days is true and in their words.

### Modified Capabilities

None.

## Impact

Interface text and two small backend rules. No stored format changes and no new network destination.

Out of scope: the redesign of the activity log, a printed copy from a document, the status of a
routine run recovered with Continue, and what `feat/ui-rounds-3` already changes.
