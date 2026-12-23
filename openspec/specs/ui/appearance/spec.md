# ui/appearance Specification

## Purpose

What the app draws for emoji, the voice orb and the page background: system emoji and CSS only, with no WebGL and no downloaded art, so the window looks the same on every machine and fetches nothing.

## Requirements

### Requirement: Emoji are the system's

The app SHALL draw emoji with the system's emoji font. It SHALL NOT download emoji art or offer an emoji style setting.

#### Scenario: An emoji in a message

- **WHEN** a message contains 🎉
- **THEN** it is drawn as text by the system font, and no network request is made for it

#### Scenario: No emoji setting

- **WHEN** the user searches settings for "emoji"
- **THEN** no emoji style setting is found

### Requirement: An agent's avatar is always visible
An agent's avatar SHALL show its emoji when the system can draw it, and the first letter of the agent's name otherwise, on the same tile. A list that names agents in plain text SHALL leave out an emoji the system cannot draw. An empty box SHALL NOT be shown for an avatar.

#### Scenario: No emoji font
- **WHEN** the agent "Investigador" has the avatar 🔎 and the system has no emoji font
- **THEN** its tile in the sidebar and on its page shows "I"

#### Scenario: With an emoji font
- **WHEN** the system has an emoji font
- **THEN** the tile shows 🔎, as before

### Requirement: Icons come from one vendored set
The interface SHALL draw every icon from one icon set, Phosphor Icons, copied into the code as path data for the icons it uses; it SHALL NOT load an icon package or font at run time. Every icon name the code uses SHALL exist in the set, so no place falls back to a placeholder.

#### Scenario: A name used in the code
- **WHEN** a page calls `icon('plug')` or a settings section names the icon `palette`
- **THEN** the icon is drawn from the vendored Phosphor glyphs, and the icons test fails if the name is missing

#### Scenario: Adding an icon
- **WHEN** a developer needs a new icon
- **THEN** they add it to `scripts/vendor-icons.mjs` and regenerate `ui/icon-glyphs.ts`, and `--check` fails while the generated file is stale

### Requirement: The selected place shows a filled icon
An icon that has a fill weight SHALL be drawn filled while the element holding it is the current place (`aria-current="page"`), selected (`.active`) or pressed (`aria-pressed="true"`), and outlined otherwise.

#### Scenario: The current pillar
- **WHEN** the user is in Chat
- **THEN** the Chat entry in the sidebar shows the filled chat bubble in the accent colour, and Projetos, Código and Agentes show outlined icons

#### Scenario: A toggled button
- **WHEN** the user rates a reply as good
- **THEN** the thumbs-up button shows the filled thumb

### Requirement: Directional icons mirror in right-to-left languages
Icons that point along the line of text (back, forward, the left and right chevrons, undo, redo, lists, quote and the sidebar toggle) SHALL be mirrored when the interface is right-to-left. Send, an up arrow, SHALL NOT change.

#### Scenario: Arabic
- **WHEN** the interface language is Arabic
- **THEN** the back button's caret points right and the undo arrow turns the other way

### Requirement: Translucent surfaces blur what is behind them, or are opaque
A translucent surface (a menu, flyout, popover, dialog, the command palette, the sticky prompt, the chat header, the composer, a toast) SHALL blur what is behind it. Where the engine draws no backdrop blur, every such surface SHALL be opaque, in either material. The backend SHALL tell the window whether the engine draws the blur; the window SHALL NOT rely on `CSS.supports` alone. Glass SHALL stay the default material and Solid SHALL stay an option in Appearance.

#### Scenario: WebKitGTK without compositing
- **WHEN** the app runs on Linux with `WEBKIT_DISABLE_DMABUF_RENDERER=1`, or without a GPU render node
- **THEN** the page is marked `data-blur="off"`, and the settings dialog, the Ctrl+K palette and every menu are opaque: no text behind them can be read

#### Scenario: Blur drawn
- **WHEN** the engine composites (macOS, Windows, or WebKitGTK with its GPU renderer)
- **THEN** glass surfaces keep their tint and blur, and the backdrop behind a dialog blurs enough that the page under it cannot be read

### Requirement: Messages stay readable over a picture
With a backdrop picture or gradient behind the chat, the column of messages SHALL sit on a soft panel of the page's colour that blurs the picture under it; where no blur is drawn the panel SHALL be the page's colour.

#### Scenario: A busy picture
- **WHEN** the person chooses their own picture as the backdrop and opens a chat
- **THEN** the picture shows at the sides and, blurred, under the messages, whose text keeps its contrast

### Requirement: The chat can use the full window width
The chat header SHALL have a button that switches the reading column between its normal width and the full width of the window, and back; Mod+Shift+E SHALL do the same and be rebindable. The choice SHALL be kept on the device. A side panel SHALL still narrow the column.

#### Scenario: Wide tables
- **WHEN** the person presses the width button in a chat
- **THEN** the messages, the sticky prompt and the composer take the window's width, and stay so after a restart until pressed again

### Requirement: Status badges reach AA contrast
The text of a status badge on its own soft tint SHALL reach 4.5:1 in both themes and SHALL use tokens. A card for something not yet available SHALL NOT be dimmed below 4.5:1.

#### Scenario: Ready badge in the light theme
- **WHEN** a Ligação is ready
- **THEN** its "Pronto" badge reaches at least 4.5:1, measured by `tokens.test.ts`

### Requirement: The person's avatar shows their initials
The avatar in the sidebar footer, its menu and Settings SHALL show the initials of the name in Settings → Profile, or a person icon when there is no name. It SHALL NOT show a letter of the English word "You".

#### Scenario: No name yet
- **WHEN** the profile has no name
- **THEN** the avatar shows a person icon, in every language

### Requirement: The main window identifies the running build
The native main window title SHALL show `Cortex v<version>` including any prerelease suffix. About Cortex SHALL show the same string as small, muted, selectable text.

#### Scenario: Release or unavailable Git
- **WHEN** a release tag is built or Git metadata cannot be read
- **THEN** the title and About show only the product and version

#### Scenario: Development checkout
- **WHEN** a non-release build has Git metadata
- **THEN** both labels append ` · dev <short HEAD>` and a trailing `*` only for local changes

### Requirement: Voice feedback follows the conversation
Voice mode SHALL draw an accent-coloured WebGL glass orb with light and dark variants, respond to microphone and playback levels, and distinguish listening, thinking, acting, speaking and pause. It SHALL retain the CSS control without WebGL or with reduced motion.

#### Scenario: Acting
- **WHEN** a tool runs during a voice reply
- **THEN** the orb changes from thinking to acting until the tool finishes

#### Scenario: Reduced motion
- **WHEN** the system requests reduced motion
- **THEN** the CSS orb supports the same pause and interrupt actions without a shader

### Requirement: Animated background is opt-in
Appearance SHALL offer Nebula alongside none, CSS presets and a custom picture. It SHALL default animation to off, treat unknown choices as none, draw at most 30 fps and pause when hidden or unfocused.

#### Scenario: A former WebGL backdrop
- **WHEN** only the old `nebula` value is stored
- **THEN** the picker marks None and no shader starts

#### Scenario: Focus returns
- **WHEN** the user returns to a visible window with Animated background selected and full motion enabled
- **THEN** Nebula resumes if WebGL is available

### Requirement: Readable command cards and emoji
Chat SHALL stack labelled streams at full width with bounded scrolling, offer expandable approval previews and include colour emoji fonts.

#### Scenario: Long output
- **WHEN** Bash prints a long path and a warning
- **THEN** the path scrolls horizontally above stderr

### Requirement: Optional local syntax highlighting
The app SHALL show plain code immediately and by default enhance visible closed snippets, artifacts, approvals and file diffs using local syntax colours without changing text, metrics, actions or diff markings.

#### Scenario: Streaming code
- **WHEN** a visible fence closes
- **THEN** its code becomes eligible for batched highlighting for the first time

#### Scenario: Plain fallback
- **WHEN** Appearance disables highlighting, the language is unknown or the input exceeds 200 KiB or 5000 lines
- **THEN** the original text remains readable without syntax colours
