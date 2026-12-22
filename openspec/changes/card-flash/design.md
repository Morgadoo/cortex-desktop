## Context

Drafts must not enter the logged routing pipeline. The generic reader may fall through to a chat model.

## Goals / Non-Goals

Only suggest actions. Do not execute them or read binary attachments.

## Decisions

Use the managed loopback endpoint directly, with no redirects or proxy. Keep lexical matches and abstain on uncertainty. After acceptance, use positional questions over short indexed excerpts and vault filenames, never model-provided paths. Keep keyword results when Flash is unavailable; a valid empty selection stays empty.

## Risks / Trade-offs

A cold server starts asynchronously. Limit the batch size and verify quality separately with real weights.
