## Context

The UX audit (U1, U3; 17/12/2026) found one blocker and several small faults. All of them are in the webview (layer `pages/app`, see docs/architecture.md) except two lines of Rust in the shell layer (`src-tauri/src/webview.rs`, `settings/schema.rs`). Nothing here runs commands, reads files or lets a model act; the download is the existing `chat_download_profile_model`, started by a click.

## Decisions

### D1. The Privado card decides from what is on the computer
`route-reason.ts` gets `isPrivateRefusal`, `recommendedOffer` and `privateActions` (pure, tested). `private-card.ts` asks `chat_model_profiles` once: with a Balanced model here the card offers it; without one it offers the download of Equilibrado's model when it fits, else the smallest that fits (it is also the quickest to fetch), plus "Turn off Private". A download over 5 GB still asks first (`downloadProfileModel`). Progress comes from `local-model-progress`, in the card itself, so the person stays in the chat; the message is resent on the downloaded profile, which `pick_local` resolves. Any downloaded local model answers any profile under Privado, so the resend works whichever was fetched.

The three backend sentences stay in Rust; the window lists them so the catalog translates them on every path (a turn's card or an errand's toast). A test reads the Rust files to keep them word for word.

### D2. Blur only where it is drawn (owner's glass rule)
Tested on WebKitGTK 2.54.3 (toolbox, X11 on Xvfb) with MiniBrowser and a test page:
- With the DMA-BUF renderer (accelerated compositing via the GPU render node), `backdrop-filter` and `-webkit-backdrop-filter` blur correctly; `will-change`/`translateZ` change nothing; a blur nested inside another blur is not drawn.
- With `WEBKIT_DISABLE_DMABUF_RENDERER=1` (the policy becomes "never"), no blur is drawn at all, and translucent fills blend badly: text shows through a 96% and even a 99% white panel. `CSS.supports` still says yes.

So the engine's own answer cannot be trusted, and a near-opaque tint is not enough without compositing. The backend sets `window.cortexBlur` (false on Linux without a `/dev/dri/renderD*` node or with `WEBKIT_DISABLE_DMABUF_RENDERER`/`WEBKIT_DISABLE_COMPOSITING_MODE` set; true on macOS and Windows); `appearance.ts` combines it with `CSS.supports` into `html[data-blur]`. With `off`, every floating surface — menu, flyout, popover, dialog (the palette is one), sticky prompt, chat header, composer, toasts — is opaque and unblurred in either material. With `on`, glass stays the default (the owner's refinement replaced "solid by default"), and the dialog backdrop blurs 14 px, because the dialog's own blur is not drawn inside it. The audit's screenshots came from the `off` case.

Alternative rejected: a near-opaque tint (92–96%) where blur fails. Measured above, it still shows text in that renderer; full opacity is the only readable choice there.

### D3. A picture behind the chat
Like Onyx's chat shell (`backdrop-blur-md` on the chat when a background is set, onyx-dot-app/onyx `web/src/sections/chat/ChatShell.tsx`), a band the width of the column runs from the top of the chat to its foot, behind the messages and the composer: the page colour at 58% with an 18 px blur, opaque where no blur is drawn. It is the chat's `::before` at z-index -1, so it never covers the chat's own children; it follows the width toggle and the side panel. The picture stays visible at the sides. Other pages keep the veil they had.

### D4. Column width
`chat/column-width.ts` keeps `normal` or `full` in a preference, applies `html[data-column]`, and draws a header button (both modes) with `aria-pressed`. Mod+Shift+E is a rebindable shortcut. The composer's ⤢ only makes the message box taller, so the two do not overlap. One default and one alternative, both one click away: no extra setting is needed.

### D5. Undo after deleting
A chat goes to the bin at once; the toast's Undo restores it (`restoreConversation`). A project has no bin, so it leaves the list at once and `chat_delete_project` runs when the 8 s toast ends (`core/undo.ts`, tested with a fake clock). Quitting within those 8 s keeps the project: the safe side.

"Recently deleted" becomes its own basic setting in Privacy (the delete dialog already pointed there); storage and backups stay advanced.

### D6. Text
Count strings use `plural()`; the five translations carry every plural category their language needs (Arabic six). Tabs that glued a label to a count ("Yours {0}") now show the label and a `tab-count`. Dates go through `dateLabel` (`Intl.DateTimeFormat` in the interface language; an ISO day is read as a local day). `scripts/ui-strings.mjs` collects `note:` strings from `local_models/catalog.rs`, and Settings → Model shows the size and the note as separate pieces. The pt "Undo" becomes "Anular", as pt-PT software writes it. Message blocks (`p`, `li`, headings, quotes, cells) and user bubbles take `dir="auto"`.

### D7. Contrast
`--success-text` (light #065f46, dark = `--success`) for status badges on their 14% tint; `tokens.test.ts` measures both badge tones on `--bg` and `--bg-elevated`. The reserved Biblioteca card keeps a dashed edge instead of 70% opacity.

## Risks

- `window.cortexBlur` is a heuristic for WebKitGTK's compositing; if WebKitGTK falls back to software without the variables set, glass shows the translucency again. The person can choose Solid in Appearance.
- A project deleted then the app quit within 8 s is not deleted.

## Platforms

Linux: D2 applies. macOS (WKWebView) and Windows (WebView2) draw `backdrop-filter`; the hint is true there. Everything else is the same on all three.
