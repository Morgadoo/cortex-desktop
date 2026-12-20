## Context

Facts already carry source, time, scope and chat. Editing text in place misattributes corrections. Existing indexes cache scoped term search.

## Goals / Non-Goals

Support 500 facts without prompt growth. Keep explicit deletion and version restoration. No background model or external service.

## Decisions

In grounding, rank scoped facts with local character vectors and term search, reserving four core and four matching slots. Rebuild vectors from text in memory. In turn, reuse the existing read tool policy and trusted chat context. Corrections use the existing write gate and sensitive-data filter. Keep prior versions with their successor outside search. Use the store migration mechanism for sealed data and preserve missing provenance as unknown. The same Rust and webview paths serve all three platforms.

## Risks / Trade-offs

Character vectors tolerate spelling variants but cannot infer arbitrary synonyms. Limit the core by priority and recency to avoid crowding out matches.
