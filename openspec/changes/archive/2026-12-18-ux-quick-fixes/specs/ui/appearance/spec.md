## ADDED Requirements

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
