# Design

## Context

The turn cache stores a separate rules folder map. Notes already records a picker grant keyed by project.

## Goals / Non-Goals

Share revocation across all rule operations on Linux, macOS and Windows. Keep decision history and repository approval independent.

## Decisions

In the existing Rust grounding layer, resolve the project's grant on each operation under the Notes metadata lock. Retain the bounded glossary read and canonical root checks. Keep the tool scoped to the turn and preserve approved repository filtering. Remove the redundant IPC and explain model access before attachment.

## Risks / Trade-offs

Checks can delay detachment while scanning the vault. Ignoring older rules settings requires users with only a rules folder to attach it explicitly in the project.
