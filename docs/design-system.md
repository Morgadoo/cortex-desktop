# Cortex Desktop design system

Start with what a person needs to do, not with a CSS class. A screen should still make sense when you cannot read its language. Group related controls, use familiar icons with short labels, and show status with a word or symbol as well as colour. Keep one main action in each decision. Put specialist options under Advanced, not in the first-run path.

## Before building a control

1. Find the intent below. Open the example and the [factory definitions](../webview/pages/app/ui/ui.ts). Use the factory, including its focus and disabled states. Pass a class only for layout.
2. No exact fit? Compose existing controls. A different page margin does not need another button variant. If the behavior is genuinely shared, extend the factory, test existing callers and show the new state in the specimen.
3. Keep a custom widget only for a distinct interaction. For example, the diagram preview switches between rendered content and code. Explain the difference, scope its CSS, provide a keyboard path and check that focus survives a redraw. Do not copy its markup into an ordinary settings page.

## Component index

Run the [offline catalog](../scripts/design-system/README.md) to compare these controls in light and dark themes, at 360 px and in Arabic. It uses the same factories and styles as the app, not copies of the components.

Paths in the last column are relative to [the app](../webview/pages/app/). Use the current implementation for option types, not a copied signature.

| Factory | Choose it for | Contract and caller responsibility | Example |
|---|---|---|---|
| `button` | A named action | Defaults to secondary, medium. Primary for the next step, danger for destructive actions. Its icon always takes the colour of its words, whatever the card around it colours. Disable while saving and explain an error. | `settings/tools.ts` |
| `iconButton` | A familiar compact action | Supply a translated title. An active class alone does not announce a toggle; expose its state. | `shell/chat-list.ts` |
| `chip` | An attachment or removable choice | Label the item and supply removal only when allowed. Do not use for static status. | `chat/composer/attachments.ts` |
| `trigger` | Opening a picker | Match the popup role to what opens, not the chevron. Restore focus on dismissal. | `chat/task-agent.ts` |
| `badge` | Status, not an action | Choose neutral, accent, success, warning or danger. Include readable text. | `chat/code-status.ts` |
| `switchInput` | An immediate on/off setting | Give it a stable name, not just “On”. Persist the change and recover on failure. | `settings/general.ts` |
| `field` | A labelled value with an optional hint | Give composite children their own names. Keep the hint useful without a placeholder. | `settings/task-limits.ts` |
| `pageHeader` | A page title and main actions | Keep the subtitle to one line where possible. Do not repeat navigation. | `pages/workflows.ts` |
| `emptyState` | A genuinely empty collection | Explain the next action. Loading, permission errors and no search results are different states. | `pages/repo-board.ts` |
| `modalHeader` | A dialog title and close action | Use the [overlay](../webview/pages/app/ui/overlay.ts) for dialog lifetime, Escape and focus handling. | `canvas/versions.ts` |
| `dialogActions` | A dialog footer | Secondary actions first, primary last. Ensure cancellation leaves data unchanged. | `chat/task-pr.ts` |
| `row` (`settings/row.ts`) | One setting: a label, a sentence and its control | The label is also the control's name for a screen reader, unless the control has its own. | `settings/general.ts` |
| `connectionRow` (`pages/connections/row.ts`) | Something to connect | One sentence and “Set up”, or what it is connected to and “Settings”. The form opens inside it. The order never depends on the state. | `pages/connections/messengers.ts` |
| `card` | Related settings | Supply a heading when the grouping needs a name. Avoid nested decorative cards. | `canvas/share.ts` |
| `segmented` | A short exclusive choice | Pass the selected value and update the model on change. Returns an element, not a setter. | `pages/connections.ts` |
| `tabs` | Switching content sections | Give panels stable identities. Keep the selected tab, focus and displayed panel in sync. | `pages/skills.ts` |

## Visual language and ownership

- [Tokens](../webview/static/styles/tokens.css) own literal colours. Use `--bg` for the page, `--bg-elevated` for floating surfaces, `--bg-input` for controls, `--text` for primary copy and `--text-secondary` for supporting copy. Prefer paired component aliases such as `--primary-btn` and `--primary-btn-text` over guessing foreground contrast. Other windows have their own `--cortex-*` family.
- Match surrounding type (`--fs-sm`, `--fs-md`, `--fw-semibold`), spacing (`--space-1`, `--space-2`, `--space-3`) and geometry (`--radius-sm`, `--shadow-raised`). Use logical inline spacing for Arabic. Do not shrink targets to fit a translation. Aim for at least 32 CSS pixels per target.
- [Cascade order](../webview/styles/app/order.txt) matters. Start with [shared components](../webview/styles/app/ui/design-system-components.css). Icon buttons also use shell/sidebar.css, badges settings/settings.css and triggers chat/composer.css. Keep page variations under a page selector. Check the [final focus rules](../webview/styles/app/ui/focus-ring.css) for clipping and contrast.
- A card in the chat is red (`error-card`) only when something failed. When nothing did (Cortex was closed, the person stopped a reply, a message was held back), add `notice` for the neutral one.
- An action that failed (not an answer) uses `ui/failure.ts`: a sentence of the app's that says what did not happen and what to do, and a program's words (Git, `gh`) under Details with Copy, never as the main text and never in a toast, which leaves by itself. `failureCard` where the action has a place (the Changes view, a task's pull request bar); `showFailure` or `attempted` where it was started from a button or a menu. The backend marks those words with `said` (`chat/toolkit/code.rs`).
- A failure that the answer itself reports gets one quiet line (`search-quiet`) with the next step, not a card that says it again. In the steps, the title of the failed step says it once, and its rows carry no second badge.
- The row under a reply is the same in Chat, in Code and in every mode: Copy, Regenerate, Good, Bad and `…`. A new action goes under `…` with its name (`ANSWER_MENU` in `chat/simple-mode.ts`), not in the row.
- A new setting, or a new group of Connections, needs search words that a person would type, not only its technical name. They are translated in the five languages; `npm run check:i18n` fails without them.
- The text of an `error-card` has the card's whole width. Put what to do about it in `.error-actions`, one row under the text at one button height, the main action first. A report's copy button goes under Details.
- A menu opens at once with what the window knows. Ask for the rest behind it, redraw only what changed, and say that you are looking only when there is nothing to show yet.
- What cannot be opened is never shown as empty. While everything saved is locked, [data-locked.ts](../webview/pages/app/shell/data-locked.ts) takes the place of the interface; where only one list is locked, `lockedArtifacts` takes the place of its `emptyState`. Say that nothing was deleted, why it does not open and what to do, with “Try again”, and offer nothing that would start over.
- A row or a card shows one button, its next step, and “…” with the rest. The control says the state: “Set up” needs no badge saying that setup is missing, and a switch that is on needs none saying that it works.
- A notice (`toast`, `undoToast`, `actionToast`) covers nothing. It has a strip of its own at the bottom for as long as it stays, and the page, the dialogs and the menus end above it. What is as high as the window uses `--page-height`, never `100vh` (a test checks it), and what floats asks `pageBottom()`. It is announced and never takes the focus; from a dialog, Tab goes to its button after the last control.
- A menu opens on the side where it fits and never over what opened it. A menu of a larger control passes it as `beside` to `popover`.
- A row of controls that is drawn again while the person may be pressing one (the message bar, the title bar) is a `KeptRow`, or a `KeptBar` of two ([kept-row.ts](../webview/pages/app/ui/kept-row.ts)): the buttons stay the same elements, so the click, the focus and the open menu stay too. What a click does goes in `onclick`, and its button comes from `pressed(event)`. Two actions that must not be taken for each other, as Send and Stop, get different names.
- A list that is drawn again in the same way, as the sidebar's, gives its rows to `Rows` and those to a `KeptRow`. A row that acts on a thing of its own has its id in `data-row`, or another one could take its place. In a list that can be long, a row is `{ key, fields, make }` and is made only when one of its `fields` changed: everything it shows is in them. What a drag or a key needs of the order is read at that moment (`sidebarOrder(…).ids()`), as the row was made for an earlier one.
- A field for code, an address, a path or a command has `dir: 'ltr'`, or is `.mono` or of type `url` or `email`, which have it from the styles. One for the person's own words has `dir: 'auto'`.
- A window that is not a `modal` keeps the keyboard with `isTab` and `trapTab` ([overlay.ts](../webview/pages/app/ui/overlay.ts)): WebKitGTK gives Shift+Tab no name, and keeps the boxes of what a folded section hides.
- A menu closes when the focus leaves it, with Tab too, and when a dialog opens. `popover` and `modal` do it, so a menu needs no code of its own for that.
- A setting is in the section that its subject names, once. A link to it passes its id, and the dialog opens the section that the schema gives. When it moves or is renamed, keep its old words as search words: `settings/kept-settings.test.ts` compares the list with the one of 23 December 2026.
- What two places say about the same thing comes from one function. How a model does on this computer is judged in Rust (`local_models/fit.rs`) and said with `verdictWords`: in words for everyone, tokens per second with advanced options. An estimate says that it is one.
- Call a setting by what it does for the person, and put the technical name in its sentence only when it helps to look it up. The old name stays among the search words, in every language.
- What needs knowledge of how Cortex works inside goes in “For specialists” (`settings/specialists.ts`), closed at the end of its section or card. In the schema, mark it with `specialist`. Its default must suit everyone else.
- “Set up” opens only what is needed to start. If a whole section is the way to one switch, use a small dialog with that switch (`openCommandsSetup`).
- No two lines of a list are alike. `modelOptions` from [model-list.ts](../webview/pages/app/core/model-list.ts) adds the version, or the id, to the models that share a name.
- Call this computer “this computer”, not by its address (`isThisComputer` in `core/remote-services.ts`). The address is for advanced options.
- A list to choose from is a `select.input`, which draws the app's own arrow (`--select-arrow`). Do not restyle one per page.
- A bar split into parts is `partsBar` ([parts-bar.ts](../webview/pages/app/ui/parts-bar.ts)): a row under it has each part's words, value and share, so nothing depends on its colours (`--part-1` to `--part-6`). A thing keeps its colour whatever the order. Use at most six parts, and let the exact ones open inside them. Example: `chat/context-view.ts`.
- Use the existing icon set and motion helpers. Check reduced motion and opaque as well as glass surfaces. Animation must not be the only indication that work finished. Preserve the layout when motion is disabled.

## What a reply shows

- Say what is happening in one line, and count what grows (“Writing code… · 312 lines”). Open long content on a click, not by itself: a long code block shows its last lines while it is written and folds when it is whole ([long-code.ts](../webview/pages/app/ui/long-code.ts)). “Show advanced options” is the place for internal names, raw input and results.
- A program or a command is one row, made by `runRow` in [run-output.ts](../webview/pages/app/chat/run-output.ts): what ran, how it ended, and the code or the output on a click. Its open state survives redraws.
- Every tool has two names in [tool-labels.ts](../webview/pages/app/chat/tool-labels.ts), for what it is doing and for what it did, in everyday words. Do not say “tool” or show a stored name. Steps with which Cortex only prepares itself are listed in [simple-mode.ts](../webview/pages/app/chat/simple-mode.ts) and show with advanced options only.
- An app being tried is shown live by [trial-view.ts](../webview/pages/app/chat/trial-view.ts), and listed afterwards with the words of [trial-steps.ts](../webview/pages/app/chat/trial-steps.ts). What moves many times a second patches itself and is hidden from a screen reader, which hears each step once.
- Give a line an arrow only when something opens under it. A menu that has nothing to offer yet says so, and never opens empty.
- State only what is known. A plan's current step is marked only while the assistant keeps the plan up to date.
- Words of the app inside a reply, its code or its steps are translated only when they are marked: buttons in Markdown and `.step-badge` always are; give anything else of the app's the `app-text` class. The `first-use` journey fails on a sentence left in English.
- What the person did (pressed Continue) is shown as that, never as words in their name. A message that the engine writes into the chat starts with a constant of `cortex-store`, which shows it as a note in the reply.
- Name a model with `modelName` from [models.ts](../webview/pages/app/core/models.ts). Its id belongs in the full list, and in a tooltip with advanced options.
- Put what a reply makes in a `.canvas-step` with a `.canvas-card` or `.image-card`: the chat rests on the last one when the reply ends.
- Program text is written left to right in every language. Use `.step-pre` or the run's output block, not a new `pre`.

## A card that waits for an answer

- The focus never moves by itself onto an answer, and never while the person is typing. A question card focuses its own field.
- The words of a question or an approval are on its card only. The step that asks stays folded while the card waits, and no status line repeats it. Steps that the app opened by itself are not remembered as the person's choice.
- From an empty message box, Shift+Tab goes to an approval card's Decline, not to Allow ([approval-focus.ts](../webview/pages/app/chat/approval-focus.ts)); the card says so. A redraw keeps the focus where it was, and an answer given by keyboard returns it to the message box.

## Copy and review

Write short English source strings. Follow the [shared glossary](../scripts/ui-glossary.json) used by the translation script for pt, es, fr, de and ar. Use European Portuguese and address the reader as **tu** (“Escolhe um projeto”, not “Selecione um projeto”). Keep product names and placeholders intact. Prefer “Guardar” to “OK” when saving is the actual action.

A dialog's button says what it does. `promptText(title, value, placeholder, action)` takes the word: “Create”, “Rename”, “Import”. A number beside a tab counts what is in it; an empty tab has none (`tabCount`). Where a name is only typed by those who know it (`/model`), say first in words what it does.

A name or a sentence that a person or a model wrote gets `dir="auto"`, so it is read, and cut when it is too long, in its own direction.

Write times, dates, numbers and prices with [locale.ts](../webview/pages/app/core/locale.ts) (`clockTime`, `shortDate`, `dateTime`, `formatNumber`, `money`), never with `toLocaleString` or a glued “$”. It follows the interface's language and the computer's clock; a test checks that nothing else does this.

Before submitting a UI change:

- [ ] Compare the default, hover, keyboard focus, selected, disabled, busy, error and empty states that apply. Check both themes, a narrow window, long translated text and Arabic RTL.
- [ ] Navigate without a pointer. Check names, descriptions, activation, dismissal and focus after list updates. Verify the hit area, not just the glyph. Check text contrast of at least 4.5:1 for ordinary text and 3:1 for focus indicators on their actual backgrounds.
- [ ] Run `npm run check:tokens`, `npm run check:i18n`, `npm run typecheck`, `npm run lint`, `npm test` and the affected journey. Attach before/after evidence with synthetic data. Static token checks cannot establish layout, focus order, semantic names or rendered contrast.

## Alignment checks after changing a shared control

| Area | Regression to check | Follow-up outside the specimen |
|---|---|---|
| Learning | Each switch has its own caption and hint. | Check the spoken name and state with a screen reader. |
| Composer | Run by opens a dialog; Thinking level opens a menu. Chevron visibility is independent. | Dismiss with Escape and check focus returns to the opener. |
| Navigation | Skills and Connections use a single tab stop. Network options are a radio group. | Check the separate email, task and diagram view selectors before reusing them. |
| CSS | Image controls no longer set clipping and borders on unrelated segments. Modal close spacing follows the inline direction. | Inspect custom canvas controls at large text sizes. |
| Focus | The theme test composites the outer ring over page, menu and input backgrounds in both base themes. | Measure glass over real backdrops; changing the toast surface in a fixture is not a contrast test. |
