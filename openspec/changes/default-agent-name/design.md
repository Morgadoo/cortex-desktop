## Context

Code home and the board share New task. Its selector submits an empty value for Cortex. Project delegation has separate model and privacy rules.

## Goals / Non-Goals

Preselect an available runner in that dialog on all three platforms. Keep other execution paths and existing tasks unchanged.

## Decisions

Use the existing repository ID and core text preference pattern. Store only an external reference, clearing it for Cortex. Hide configuration under repository actions. Resolve against the current task agents when opening the dialog and submit only the visible choice. Keep the existing backend validation, approvals and sandbox boundaries.

## Risks / Trade-offs

A disconnected agent may return. Fall back to Cortex without erasing the preference or substituting another external agent. No data leaves the device to save or resolve a preference.
