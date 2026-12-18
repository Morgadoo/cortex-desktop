## 1. Privado without a local model (U1-01)

- [x] 1.1 `route-reason.ts`: `NO_LOCAL`, `NOT_HERE`, `NO_CLOUD` as catalog text; `isPrivateRefusal`, `recommendedOffer`, `privateActions` (design D1)
- [x] 1.2 `chat/private-card.ts`: the card with the download, its progress and the resend; `live-turn.ts` uses it for every Privado refusal
- [x] 1.3 Tests: the card's actions, the offer, the translations, the sentences match the Rust ones

## 2. Glass and backgrounds (U3-01, owner's glass rule)

- [x] 2.1 Test `backdrop-filter` in WebKitGTK 2.54 with and without compositing; record it in design D2
- [x] 2.2 `webview.rs`: `window.cortexBlur`, with a Rust test; `appearance.ts`: `blurDrawn` and `html[data-blur]`
- [x] 2.3 `glass.css`, `tokens.css`: opaque surfaces where no blur is drawn; a stronger dialog backdrop under glass; the blurred panel behind the chat column over a picture
- [x] 2.4 Tests: the material per engine capability; every glass surface has an opaque fallback

## 3. Column width

- [x] 3.1 `chat/column-width.ts`, header button, Mod+Shift+E, `html[data-column]` CSS (design D4)
- [x] 3.2 Test: the width is read back and remembered

## 4. Text (U3-07, U1-14, U3-13, U3-17)

- [x] 4.1 Count strings through `plural()`; Ligações' tabs as label and count
- [x] 4.2 "Esvaziar"; `dateLabel` for ISO dates; the avatar from the name or a person icon; model notes in the catalog; `dir="auto"` on message blocks
- [x] 4.3 Translations in pt, es, fr, de, ar; tests for `dateLabel` and `initialsOf`; plural forms checked by `check:i18n`

## 5. Deleting (U1-05)

- [x] 5.1 `recently-deleted` basic setting and its card; storage stays advanced
- [x] 5.2 `core/undo.ts` and `undoToast`; Undo for a chat (restore) and a project (deferred delete); test with a fake clock

## 6. Privado mark and contrast (U1-04, U3-18)

- [x] 6.1 `chat/composer/private-badge.ts` in the composer; refreshed when a chat opens and when Privado is switched
- [x] 6.2 `--success-text` token and badge rules; the reserved card not dimmed; `tokens.test.ts` measures the badges

## 7. Checks

- [x] 7.1 Before and after screenshots in the app on its own display
- [x] 7.2 CONTRIBUTING "Before you push", `generate-types.sh --check` (LC_ALL=C), `openspec validate ux-quick-fixes --strict`
