## Why

R5 (Projetos e apps), from the game and budget-app trials of 22 December. An app made in Cortex cannot keep anything: it runs in a frame with an opaque origin, where `localStorage` throws. A game loses its world and a small tool loses its data every time it is opened. Worse, the four household-budget apps the model made in one trial stopped working: they call `localStorage` without a guard, it throws, and what was typed is never shown.

## What Changes

An app keeps its own data between openings. The `localStorage` and `sessionStorage` that models already write just work: Cortex puts a stand-in before the app's scripts, filled with the app's data when the page is served, and writes changes back through the frame's host. The data belongs to the app, not to a version, stays on this computer, is sealed like the app's versions and is deleted with it. A temporary chat's app keeps it in memory only. The "More actions" menu of an app shows how much it saved and clears it.

Out of scope: IndexedDB, cookies, data for MCP interfaces or shared and downloaded copies of an app, reading or editing the data in Cortex, and moving data between apps.

## Capabilities

### Modified Capabilities
- `artifacts/app-sandbox`: an app may keep its own data.

## Impact

A new file per app in the artifact store, a served script, three commands, a small page for an app's own window, the tool description. The frame's `sandbox` attribute and the app's content security policy stay as they are. No network request. Linux only is verified, by the owner's decision of 22 December; nothing added is specific to it.
