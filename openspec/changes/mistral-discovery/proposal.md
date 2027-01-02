# Proposal

## Why

R5 Models, from “Uma chave deve dar origem a escolhas independentes por função” in Integração automática da Mistral: the bundled catalogue cannot tell which models a key can use.

## What Changes

Use the model list from explicit verification or refresh for chat and profiles. Keep manual settings and specialist metadata. Voice, OCR, embeddings and other specialist operations are out of scope.

## Capabilities

### New Capabilities
- `models/mistral-discovery`: account-specific model availability and selection.

### Modified Capabilities

## Impact

Rust provider settings, commands, model resolution, Setup and advanced provider settings on Linux, macOS and Windows.
