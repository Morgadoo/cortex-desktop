## Context

`first-run` and `everyday` already cover most steps. The settings checklist needs a real account. The runner currently stops apps by matching command lines.

## Goals / Non-Goals

Verify both destinations and basic settings offline. Keep the written steps useful on Linux, Windows and macOS. Linux WebDriver cannot certify native installers on the other platforms.

## Decisions

Reuse existing steps and the loopback mock with a disposable local provider. Check the visible reply and the model request. Use a dedicated process group per driver so cleanup affects only that run. Keep fixtures and screenshots in the test layer, separate from personal files and credentials. Use the existing document tool and approvals; add no production commands or modules.

## Risks / Trade-offs

A simulated answer verifies routing but cannot establish model quality or download behaviour. Label these limits and the separate profiles in the guide. Describe screens in text so documentation remains searchable and small.
