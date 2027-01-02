# Design

## Context

The provider verifier discards model metadata. Custom IDs constrain automatic profiles.

## Goals / Non-Goals

Share one offline inventory across Linux, macOS and Windows. Specialist protocols and automatic background requests are excluded.

## Decisions

In the Rust models layer expose `crate::chat::providers::mistral::inventory(&ProvidersFile) -> Option<&Inventory>`. `Inventory.models: Vec<Model>` exposes `id: String`, `aliases: Vec<String>` and `supports(&str) -> bool` for API capability names. Store minimal metadata in sealed settings separately from custom IDs. A missing inventory means unverified. Invalidate on key or endpoint changes and reject stale responses by generation.

Use the existing provider key and egress checks, a bounded GET without redirects and the existing normalized base. Explicit verification in Setup or refresh in advanced Settings authorizes only this listing. No command execution, user files or model actions. Prefer eligible Mistral 5 Nano, Mistral 5 Flash and Large respectively for Rápido, Equilibrado and Inteligente. Accept advertised 5-0 names. Keep Ministral 8B and Small as fallbacks for the first two profiles. Keep preview models manual.

## Risks / Trade-offs

Missing capability flags can leave no eligible models. Explain that state and preserve pinned IDs for review. Offline data may be stale; keep the last successful discovery date.
