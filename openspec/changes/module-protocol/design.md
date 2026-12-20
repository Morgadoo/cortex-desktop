## Context

R8.25 mirrors a saved skill into a strict v1 envelope. Agents are configurations, tools have a registry, and live runs already have a control log. A common service would duplicate their ownership and place private content on another path.

## Goals / Non-Goals

Describe a reversible composition contract across all desktop platforms. Keep existing clients, storage and sandbox boundaries. This change only designs the contract; no runtime, marketplace or automatic discovery.

## Decisions

- Project optional `module.yaml` and native records into one descriptor. Keep pure types in `chat/base` (0), future local bindings in `storage` (0), native skill and agent readers in `automation` (2), and dispatch in `turn` (2). Pass resolved inputs down to layer 1 adapters. Commands (3) stay thin. No new kernel I/O.
- Bind explicit providers by project and digest. A grant limits composition; existing tool approval, exposure, classification, sandbox and egress checks still decide each effect. Only the host reaches `chat::secrets`.
- Use JSON-RPC shapes at adapters and typed calls internally. Project minimal CloudEvents metadata from authoritative sources. Preserve live-run controls, board snapshots and trace privacy.

## Risks / Trade-offs

Mutable folders can drift: check the snapshot before use and pause on mismatch. Legacy records can lack origins: keep them unknown. A failed rule check must precede effects; validation after execution cannot undo an external write. Disabling composition restores the original routes without rewriting files. See `docs/protocolo-de-modulos.md` for the worked example and rollout gates.
