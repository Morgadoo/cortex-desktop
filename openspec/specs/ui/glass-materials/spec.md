# ui/glass-materials Specification

## Purpose

Let people adjust glass surfaces while keeping text legible against changing backgrounds.

## Requirements

### Requirement: The glass has three materials and an intensity
With the Liquid Glass material, Settings → Appearance → Material SHALL offer "Transparente", "Normal" and "Fosco" and an "Intensidade do vidro" slider from 0 to 100, shown only while Liquid Glass is chosen. Normal at 50 SHALL be the default and SHALL look as the glass did before. Transparente SHALL be clearer and less blurred than Normal, Fosco more opaque and more blurred, and a higher intensity SHALL make the glass clearer, blur more and light the rim more.

#### Scenario: Choosing a material
- **WHEN** the person chooses Liquid Glass and then Fosco
- **THEN** the composer, menus and dialogs become more opaque and more blurred, and the choice is kept for the next start

#### Scenario: Solid material
- **WHEN** the person chooses the solid material
- **THEN** the glass materials and the intensity slider are not shown

### Requirement: Text on glass keeps its contrast over any backdrop
The window SHALL sample the backdrop it paints (a preset, or the person's picture under its veil) when the backdrop, theme, palette or window size changes, and SHALL raise each tint (the messages' panel, the composer, the floating surfaces) to the least opacity at which muted text on it reaches 4.5:1 over its region, or over the page's own colours without a backdrop, in every material and intensity.

#### Scenario: A bright picture in the dark theme
- **WHEN** the person chooses a nearly white picture as the backdrop, lowers the veil, and uses the dark theme
- **THEN** the panel under the messages is darker than the material alone would make it, and muted text on it reads at 4.5:1 or more

#### Scenario: Transparente over a busy picture
- **WHEN** the person chooses Transparente at the highest intensity over a busy picture
- **THEN** the composer and menus are as clear as AA allows, and their text keeps 4.5:1

### Requirement: The glass's rim is bevelled, not refracted
Glass surfaces SHALL show a bevel at the rim (a lit band inside the top edge, a shaded band along the bottom and a faint inner glow) that scales with the material's light. No stylesheet SHALL use an SVG filter reference in `backdrop-filter`, which WebKitGTK parses and then draws with no filter at all.

#### Scenario: The composer at rest
- **WHEN** the glass material is on and nothing is moving
- **THEN** the composer's top inner edge is lit and its bottom inner edge is shaded, and its blur is drawn

### Requirement: The glass softens while the window is in the background
When the window loses the focus, as Tauri reports it, the glass SHALL catch less light (the rim and the bevel) and its shadow SHALL flatten; when the window is focused again the glass SHALL return to its full look.

#### Scenario: Switching to another app
- **WHEN** the person switches to another window
- **THEN** the Cortex window's glass rims and bevels dim and its shadows flatten, and they come back when the person returns

### Requirement: Transparency can be reduced
Settings → Appearance → Readability SHALL offer "Reduzir transparência". When it is on, or the system asks for reduced transparency where the engine reports it, menus, dialogs, popovers, the sticky prompt, the composer, the chat header and the panel over a backdrop picture SHALL be opaque, with no blur, no light and no glow, and their text SHALL keep the theme's AA contrast.

#### Scenario: Turning it on
- **WHEN** the person turns on Reduzir transparência with a backdrop picture
- **THEN** the panel under the messages and every glass surface are opaque, the picture shows only at the sides, and nothing glows while the AI works

### Requirement: Glass layers are shared, not per item
A row of items (buttons, chips, table header cells) SHALL NOT draw a `backdrop-filter` per item; it SHALL share one surface or be opaque.

#### Scenario: A spreadsheet with many columns
- **WHEN** a sheet with 26 columns is shown
- **THEN** its sticky header row adds no `backdrop-filter` layer per column

### Requirement: The panel over a picture fades in at its sides
Over a backdrop picture or gradient, the messages' panel SHALL fade in from the picture at its left and right sides over about 96 px along an eased curve, its tint and its blur together, so there is no hard vertical line, while the column of messages SHALL sit on the full panel.

#### Scenario: A busy picture
- **WHEN** the person chooses a busy picture as the backdrop and opens a chat
- **THEN** the picture turns gradually into the blurred panel at each side of the column, and the messages keep their contrast

### Requirement: Menus blur what is behind them from the first frame
A menu or popover SHALL blur what is behind it while it opens as well as when it is open; no ancestor of a blurred surface SHALL fade its opacity.

#### Scenario: Opening the model menu over a picture
- **WHEN** the person opens the model menu over a busy backdrop picture
- **THEN** the picture behind the menu is blurred, not only tinted, during the opening animation and after it
