# ui/accessibility Specification

## Purpose

Defines how the interface stays readable and usable without a mouse: type sizes, weights and line heights come from tokens, colours meet WCAG AA in both themes and every palette, keyboard focus is always visible, targets are large enough, motion can be reduced, and menus, dialogs and icon buttons expose their roles and names.

## Requirements

### Requirement: Type comes from tokens
Every font size, font weight and unitless line height in the interface's stylesheets SHALL be a token from `tokens.css` (or a size relative to its parent in `em` or `%`). No text SHALL be smaller than the smallest size token, `--fs-2xs` (11 px).

#### Scenario: A literal pixel size is added
- **WHEN** a stylesheet under `webview/styles/app/` or `webview/static/styles/` other than `tokens.css` declares `font-size: 12px`
- **THEN** `npm run lint` fails and names the file, line and rule

#### Scenario: A literal weight in a shorthand
- **WHEN** a stylesheet declares `font: 600 12px/1.5 monospace`
- **THEN** `npm run lint` fails

#### Scenario: A relative size
- **WHEN** a stylesheet declares `font-size: 0.86em`
- **THEN** the check passes

### Requirement: Colours come from tokens and every token is defined
A stylesheet other than `tokens.css` SHALL NOT contain a colour literal (hex, `rgb()`, `hsl()`, `oklch()` or a named colour other than `transparent` and `currentColor`), except a colour computed from a hue variable set by the interface. Every `var(--name)` without a fallback SHALL name a property defined in a stylesheet or set by the interface's code.

#### Scenario: A hex colour in a component stylesheet
- **WHEN** a rule in `webview/styles/app/` declares `color: #333`
- **THEN** `npm run lint` fails

#### Scenario: An undefined token
- **WHEN** a rule uses `var(--card)` and nothing defines `--card`
- **THEN** `npm run lint` fails and names the token

### Requirement: Text meets WCAG AA contrast
In the light and the dark theme, every text colour token SHALL reach 4.5:1 on every surface token and on the hover and selected backgrounds over menus and the sidebar, and text on a solid fill (accent, danger, success) SHALL reach 4.5:1. The accent, which draws the focus ring and selected controls, SHALL reach 3:1 on the page, menu and input surfaces.

#### Scenario: Muted text on a bubble in the dark theme
- **WHEN** the tests measure `--text-muted` on `--bg-bubble` in the dark theme
- **THEN** the ratio is at least 4.5:1

#### Scenario: The error toast in the dark theme
- **WHEN** an error toast is shown in the dark theme
- **THEN** its text on the danger fill reaches at least 4.5:1

#### Scenario: A token below AA
- **WHEN** a change sets a text token to a colour below 4.5:1 on a surface token
- **THEN** `npm test` fails and names the pair, theme and ratio

### Requirement: Palettes and accents meet the same contrast
Every built-in palette and accent preset SHALL meet the contrast of "Text meets WCAG AA contrast" with its own surfaces and accent, and the text colour on an accent SHALL be chosen by measured contrast for any accent the user picks.

#### Scenario: A custom oklch accent
- **WHEN** a palette's accent is an `oklch()` colour
- **THEN** the primary button's text is whichever of near-black and white reads better on it, at least 4.5:1 for every built-in palette

#### Scenario: A palette's muted text
- **WHEN** the tests measure `--text-muted` on the bubble of each built-in palette in the dark theme
- **THEN** every ratio is at least 4.5:1

### Requirement: Keyboard focus is always visible
Every control reachable with Tab or the arrow keys SHALL show a visible focus indicator when focused from the keyboard: the focus ring for buttons, links, tabs and switches, an accent border for fields, and an accent ring inside menu entries. A rule SHALL NOT remove the outline on focus without drawing another indicator.

#### Scenario: Moving through a menu with the arrow keys
- **WHEN** the user opens the + menu from the keyboard and presses the down arrow
- **THEN** the focused entry shows an accent ring, not only a hover tint

#### Scenario: A rule hides the focus
- **WHEN** a stylesheet declares `.x:focus-visible { outline: none }` with no other indicator
- **THEN** `npm run lint` fails

### Requirement: Targets are at least 32 px
Every icon button SHALL have a pointer target of at least 32 by 32 px, even where it is drawn smaller.

#### Scenario: A tiny icon button
- **WHEN** the user clicks within 32 px around the centre of a 22 px icon button
- **THEN** the button receives the click

### Requirement: Motion can be reduced
When the system asks for reduced motion and Animations is Automático, or the user chooses Reduzidas or Desligadas in Appearance, movement and smooth scrolling SHALL stop: reduced keeps only short fades, off keeps none. Loading indicators SHALL then show a static, readable state, never a frozen frame.

#### Scenario: System preference
- **WHEN** the operating system's reduced-motion preference is on
- **THEN** menus and dialogs appear without animation and scrolling jumps instead of gliding

#### Scenario: A running step with reduced motion
- **WHEN** Animations is Reduzidas and a step runs
- **THEN** its icon and the status dots show still at full readability, not stopped at a random angle or a faint frame

### Requirement: Menus and dialogs expose their roles
A popover holding a menu SHALL have `role="menu"`, its entries `role="menuitem"` (`menuitemcheckbox` with `aria-checked` for an entry with a switch), and the control that opened it `aria-haspopup="menu"` and `aria-expanded` reflecting whether it is open. A dialog SHALL have `role="dialog"`, `aria-modal="true"` and a name from its heading; Tab SHALL stay inside it, and closing it SHALL return the focus to where it was.

#### Scenario: Opening the + menu
- **WHEN** the user opens the composer's + menu
- **THEN** the menu has `role="menu"`, each entry `role="menuitem"`, and the + button `aria-expanded="true"`; after Escape it is `"false"` and the focus is back on the + button

#### Scenario: Tabbing in a dialog
- **WHEN** a confirmation dialog is open and the user presses Tab past its last button
- **THEN** the focus moves to its first control, not to the page behind

### Requirement: Icon-only buttons have a name
Every button that shows only an icon SHALL have an accessible name (`aria-label`) in the interface language, the same text as its tooltip.

#### Scenario: A hand-built icon button
- **WHEN** a page builds `h('button', { class: 'icon-btn', title: 'Delete' }, icon('trash'))`
- **THEN** the button has `aria-label="Delete"`, translated like the title

#### Scenario: A button with text
- **WHEN** a button has visible text and a title
- **THEN** no `aria-label` is added, so its name is the visible text

### Requirement: Toasts are readable in every material
A toast's text SHALL meet the contrast of "Text meets WCAG AA contrast" against the surface it is drawn on, in the solid and the glass materials, in both themes, for information and error toasts alike.

#### Scenario: A toast under glass
- **WHEN** the glass material is on and the app shows "Restore point 1 made."
- **THEN** the toast's text has the ordinary text colour on the glass tint, and an error toast the danger colour

### Requirement: Shared fields expose their labels and hints
The interface SHALL associate the visible field label with its native control and expose the hint as a description without discarding existing descriptions or names. A composite field SHALL name the group without relabelling individual controls.

#### Scenario: Two settings use the same label
- **WHEN** a person activates the second label
- **THEN** only the second control receives the native label action and its description includes its own hint

### Requirement: Shared tab strips support keyboard navigation
Each shared tab strip SHALL provide one tab stop, expose selection, support directional arrows in visual order and Home and End, and retain focus after activation and redraw.

#### Scenario: Keyboard navigation in Arabic
- **WHEN** focus is on a middle tab in a right-to-left strip and the person presses Left
- **THEN** focus moves to the adjacent tab on the left and the selected tab and visible panel agree after activation

#### Scenario: Leaving the strip
- **WHEN** the person presses Tab from the selected tab
- **THEN** focus leaves the strip instead of visiting each remaining tab
