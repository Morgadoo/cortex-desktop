## Context

The report (`ui-motion-report.md`, §1–3, §9 P1–P2) was checked against the code at 06b91fd8:

- `StreamText.update()` (`chat/live-turn.ts`) converts the last Markdown block again on every frame and `fadeInFresh()` wraps only the characters of that frame, so the 350 ms fade is destroyed one frame later.
- Text is shown as soon as it arrives: network chunks of 20–100 characters show as jumps.
- `.toast` centres with `transform: translateX(-50%)` and enters with `pop`, whose keyframe sets `translateY(4px)` and drops the centring for 150 ms: it slides sideways. It and dialogs and popovers are removed with `remove()`.
- `@keyframes shimmer` is defined in `chat/sources-citations-skills.css` and `chat/code-runs.css` (the second wins, with the image placeholder's phase); `.popover` is animated by `pop` (`menus-dialogs.css`) and `pop-in` (`design-system-components.css`).
- `.status-line` is a flex row with `gap: 10px`, and the pending phrase is three spans: "Plano atualizado", " · ", "…" show apart.
- A group with only a thought: `groupSummary()` says "Thought"/"Thinking", `renderReasoning()` says it again in its step row, and `statusOf()` a third time while it runs.
- "[called tool X with {…}]" is how rig-core (`completion/history.rs`, `tools_as_text`) writes earlier tool calls into a request that declares no tools. Cortex sends no tools on the last step (`engine/steps.rs`), so the model sees that text and sometimes writes one more itself.
- "Show more" is inside `.bubble`, which `core/i18n.ts` never translates (user text).
- Reduce motion sets `animation-duration: 0.01ms !important; iteration-count: 1`, which leaves loops on their last frame (dots at 25 % opacity, the spinner at a random angle).

## Goals / Non-Goals

Goals: one motion vocabulary in tokens; an Animations setting with a meaning per level; exits for everything that has an entry; a paced, fading, healed stream that costs less per frame than today. Non-goals: the P3 indicators and micro-interactions, sounds, icons (proposal, Out of scope).

## Decisions

### D1. Motion levels on the root, tokens per level
`theme/appearance.ts` resolves the setting to `full | reduced | off` (`resolveMotion(setting, systemReduces)`, pure, tested) and writes `:root[data-motion]`; Automático listens to `prefers-reduced-motion` changes. `tokens.css` sets the durations and `--motion-distance` per level: reduced keeps fades at most 150 ms with no movement (`--motion-distance: 0`) and no text fade; off sets every duration to 0 ms. Loops are named in one rule per level that gives them a static state (`animation: none` plus a readable opacity), so no `!important` blanket is needed. `ui/motion.ts` `motion()` reads the attribute for JavaScript. The separate small windows (dictation, quick search) keep their own `prefers-reduced-motion` rules; they do not load the app's stylesheet.

### D2. Setting "Animations" is advanced and replaces the switch
Per the project rule and the owner's "a doubt becomes a setting": the default (Automático) is right for nearly everyone, so the choice sits in the advanced level of Appearance as a schema setting `animations` (choice `auto|full|reduced|off`). The window keeps it in `cortex.readability` (`Readability.animations`), as the switch was. No migration (config rule): a stored `reduceMotion` is ignored.

### D3. Exits with a class, removed on `animationend`
`ui/motion.ts` `leave(el)` adds `.leaving`, removes the element on `animationend` or after a 250 ms safety timeout, and removes it at once when motion is off. Dialogs and popovers that are leaving lose their role in queries (`:not(.leaving)` in `stop-on-esc.ts`, `welcome.ts` and the composer), get `pointer-events: none`, and Escape skips them. The toast is centred with `inset-inline: 0; margin-inline: auto; width: max-content`, so its animation can use `transform` freely.

### D4. RevealPacer: a deadline per arrival, not a constant speed
The report's sketch (speed ∝ backlog) is exponential: a 100-character burst would show its last word about 500 ms late. The pacer instead records when each piece of text arrived and shows it by `arrival + lag`, spreading the backlog evenly until the newest piece's deadline. The lag is 150 ms and grows towards 250 ms when pieces arrive in bursts far apart (a running average of the gaps), so a 300 ms burst cadence flows instead of stopping; any text past its deadline is shown (the hard bound), except the start of a word whose end has not arrived yet, which waits for it up to 500 ms (an Arabic letter shown alone takes another form, and half a word reads as a typo). It snaps forward to the end of a word (a line in an open code fence); a run of 24 characters without a space (Chinese, a long URL) is shown by characters. More than 2000 characters behind (a hidden window, a pasted answer) shows everything. The view asks for no frame while everything is shown, so the first frame after a quiet spell counts as one frame, not as the silence (which made a burst land a quarter at once), and the time between arrivals is kept apart from the pending pieces, which are forgotten once shown. When the stream ends it drains within 120 ms. Animations off shows text as it arrives; reduced still paces but does not fade. Pure and tested with a fake clock.

### D5. A fast path for plain text
When only the last block changed, it is drawn as one `<p>`, the old source is a prefix of the new, the addition has no Markdown character (`` *_`[]()<>\$~|#!: ``… the report's list plus `:`, `@` and `/` for links GFM would make), no line break, healing changed nothing, and the paragraph ends in text: the addition is appended as a `span.fresh` text. No conversion, and earlier spans keep their fade.

### D6. Fade that survives a redraw
`StreamText` keeps the recent growths of the drawn text (`{ chars, at }`, newest last, at most 400 ms old). After converting the last block again it wraps those characters again, from the end backwards, each in a `span.fresh` with `animation-delay: -age`, so each fade continues where it was. Only opacity: no transform or blur on inline text, so wrapping, kerning and Arabic shaping do not change. Code, `pre` and KaTeX are skipped. Growths and the walk both leave out the text nodes that are only whitespace (the line ends Markdown puts between blocks): counted on one side only, they shifted every fade one letter into a word.

### D7. Our own Markdown healer, not `remend`
`remend` 1.5.2 is Apache-2.0 with no dependencies, but 39 KB and five files for cases this renderer does not need. `chat/heal-markdown.ts` (about 90 lines, tested) heals only the last block while it streams: closes an open inline code span, `**`, `*`, `__`, `_` and `~~` (left- and right-flanking runs, so `snake_case` and `2 * 3` are left alone; an opener with nothing after it is dropped instead), shows the text of a half-written link `[text](htt` and drops a half-written image. It leaves code fences and `$$` alone (a half formula would flash a KaTeX error). A block drawn healed is drawn again when it stops being the last.

### D8. Status line and the thought group
The status line keeps its icon and puts its phrase, hint and timer in one span, so the gap only separates the icon. A group whose only member is a thought draws the thought's text without its own step row; the group's title says "Thinking" or "Thought for 4s". The status line is not drawn while the tail is a thought or a running step of an open group (its title already says so); it stays for "waiting for the first token", between steps, a question and compaction.

### D9. Waiting dot, scroll and announcements
A `span.stream-wait` is placed after the text when the received text has not grown for 800 ms while the turn runs; it is removed on the next growth. `chat/follow-bottom.ts` owns following the bottom: a wheel or key scroll up turns it off at once, scrolling back within 80 px of the bottom turns it on, and it does not scroll while text is selected in the chat; the scroll is set in the same frame as the DOM writes (one layout read), never smooth while streaming. The live answer has `aria-busy="true"`; when the turn ends a polite, visually hidden status region says "Answer ready" ("Resposta pronta").

### D10. "[called tool …]"
The last step's prompt now says no tool runs and the earlier calls are only shown as "[called tool …]" text, so it must not write one. The answer also hides any such line (`hidePseudoCalls`) when drawing, streaming or finished, since a stored answer from before stays as it was. Changing rig's request shape (sending the tools with `tool_choice: none`) was not chosen: providers treat it differently and it is outside this change's area.

## Platforms

All of it is CSS and TypeScript in the webview: WebKitGTK (Linux), WKWebView (macOS) and WebView2 (Windows) support CSS animations, `animation-delay`, `matchMedia('(prefers-reduced-motion)')` and `aria-busy`. Automático follows each system's own setting (GNOME "Animations", macOS "Reduce motion", Windows "Animation effects").

## Approval and sandboxing

Nothing here runs commands, reads files or lets a model act.

## Risks / Trade-offs

- A pause of up to 250 ms between arrival and display: the price of a steady pace. Animations off removes it.
- The fade's re-wrapping counts characters from the end; when a redraw shortens earlier text (a list marker absorbed), a few characters may fade again. Only opacity, for at most 400 ms.
- Hiding "[called tool …]" lines changes what the answer shows, not what is stored; copy takes the shown text.
