## Why

R2 (Chat) and R5 (Projetos e apps), from the game trials of 22 December. Every version card of an app started its own copy at once and none stopped. With five or six copies of a game the page grew from 308 to 911 MB and one edit froze the window for 1.35 s. A redrawn reply also started the app again, losing what the person was doing.

## What Changes

A chat runs one app at a time: the newest one. Other cards show the title, the version and "Run this version", which stops the running copy. A redrawn or finished reply keeps the running app as it is. A card scrolled far away, or covered by the side panel, a dialog or the app's own window, does not start a second copy.

Out of scope: keeping an app's data between openings (change `app-storage`), MCP interfaces, HTML previews, and the number of apps in the side panel's split view.

## Capabilities

### Modified Capabilities
- `artifacts/app-sandbox`: how many copies of an app run in a chat.

## Impact

Interface only. One new string. No stored data, setting or network request. Verified on Linux only, by the owner's decision of 22 December.
