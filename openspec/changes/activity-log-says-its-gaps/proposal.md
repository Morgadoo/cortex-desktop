## Why

A log that people trust must say when it has gaps. `record` never stops an action, so every failure to write was only a line in the app's own log file: with no keychain, a full disk or a damaged log, the activity window showed nothing missing and said "Intact: 0 entries checked".

## What Changes

- While the log cannot record, both activity windows and the card in Settings say so, with the reason and what to do. "Intact" speaks only of entries that are there.
- What was not recorded is counted, across restarts when a disk allows it, and said by one `gap` entry once the log can be written.
- A part of the log that cannot be read is named where the list is shown, by the days around it.
- Removing old entries that fails no longer costs the entry that triggered it.
- A log too damaged to continue can be cleared.
- The refusal of a remote voice, image, video or vector operation for want of an entry says why and what to do.

Out of scope: recording without a key (the log stays always sealed); any change to which operations require their entry first.

## Capabilities

### Modified Capabilities
- `permissions/activity-log`: gaps and unreadable parts are said.

## Impact

`chat/storage/audit`, the activity windows and card, five translations. A new entry kind, `gap`, which earlier versions report as damaged, and a small plain file beside the data folder. No difference between Linux, macOS and Windows.
