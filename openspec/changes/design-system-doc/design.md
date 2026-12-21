# Design

## Context

The 14 factories in `webview/pages/app/ui/ui.ts` are the starting point. `scripts/check-tokens.mjs` passes on 87 stylesheets at the reviewed revision. It does not check control semantics, layout or focus retention. `docs/reports/04-design-e-simplificacao.md` is a historical audit, not a component API.

## Goals / Non-Goals

**Goals:** Make the existing language discoverable, demonstrate real controls and distinguish guarantees from caller responsibilities. Keep guidance usable by people and agents across the three desktop platforms.

**Non-Goals:** A second widget library, new branding, framework or production route. Do not equate static checks with accessibility certification.

## Decisions

1. Link `docs/design-system.md` from `AGENTS.md`. Start with intent → factory → real consumer → exceptions. Cover button, iconButton, chip, trigger, badge, switchInput, field, pageHeader, emptyState, modalHeader, dialogActions, card, segmented and tabs. Reuse before extending. Limit extra classes to layout. Explain icon plus text, status beyond colour, short copy, progressive disclosure and Advanced.
2. Link `webview/static/styles/tokens.css`, `webview/styles/app/order.txt` and actual CSS owners. Distinguish semantic colours, aliases, type, spacing, radii, motion and glass. Render a test-only specimen with the app factories and production styles, not duplicated HTML or handwritten palette samples. Cover default, focus, selected, disabled, busy, error and empty states where applicable.
3. Keep behavior corrections in separate test-first commits in the shared webview UI layer. `field` currently emits an unbound sibling label. Preserve explicit names and existing description IDs. `tabs` only handles clicks; use one focusable tab and keep selection, panel and focus in sync after redraw. Do not apply tab semantics to unrelated exclusive choices.
4. Record outstanding exceptions with source and owner: unnamed Learning switches, trigger popup semantics in task-agent, two global `.segmented` styles, specialized segments, and focus contrast measured before alpha composition. Track these separately from the guide. Never document a future guarantee as current behavior.
5. Keep reviewed product terms in local data used by the translation tooling layer. Reuse actual catalog entries for pt, es, fr, de and ar. Test `translate_batch` with a fake transport; no service, credentials, user data or app permissions. The specimen runs against synthetic data in an isolated test webview. No model actions or production filesystem access.

## Risks / Trade-offs

Detect drift by comparing factory exports, referenced tokens and glossary coverage to source. Avoid brittle whole-screen pixel gates: compare computed styles and keyboard behavior, supplement with screenshots in both themes, narrow layout and RTL. Roll back behavior commits independently if a caller regresses.
