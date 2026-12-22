## Decisions

Use the existing model gate and persisted conversation flag in the turn layer. Decide by provenance, since summaries need not contain the original bytes. Refuse before hooks, approval and execution. Check again after reads and before answer hooks. Admit only reviewed local operations, retaining their normal approval and sandbox requirements. No new commands, permissions or services.
