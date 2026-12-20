# ui/glass-light Specification

## Purpose

Use light to indicate activity on glass surfaces while preserving readability and motion preferences.

## Requirements

### Requirement: The glass has light
With the glass material, the main column SHALL show a still field of light of the accent (about 5 %) and a violet (about 4 %) behind its content, painted once and never animated, except over a backdrop picture. The composer, popovers and dialogs SHALL have a 1.5 px rim that lights up where the pointer is nearest, from 90 px away, and sidebar rows, menu entries, cards and quiet buttons SHALL be lit from the pointer on hover. The solid material SHALL show none of this.

#### Scenario: The pointer near a menu
- **WHEN** the glass material is on, Animations is Completas, and the pointer moves over an open menu
- **THEN** the menu's rim is brightest at the point nearest the pointer and the entry under the pointer is lit from it

#### Scenario: Solid material
- **WHEN** the person chooses the solid material
- **THEN** there is no ambient light, no rim light, no hover light and no glow round the composer

### Requirement: The composer glows while the AI works
With the glass material, while the visible chat's answer runs (streaming or a tool running), a thin ring of light SHALL travel round the composer and a soft bloom SHALL breathe behind it; both SHALL fade out when the answer ends. The loop SHALL animate only `opacity` and `transform`, and SHALL stop while the window is hidden or not focused.

#### Scenario: An answer streams
- **WHEN** the person sends a message in the glass material and the answer starts streaming
- **THEN** a ring of light travels round the composer until the answer ends, and then fades out

#### Scenario: The window goes to the background
- **WHEN** the window loses focus while an answer streams
- **THEN** the ring stops where it is, and moves again when the window is focused

### Requirement: The light follows the Animations setting
The pointer light SHALL run only with Animations at Completas (Automático follows the system's reduced-motion setting) and where the engine draws the blur. With Reduzidas, or where no blur is drawn, the ring and bloom SHALL stand still while the AI works; with Desligadas there SHALL be no glow. At rest nothing SHALL animate.

#### Scenario: Reduced motion
- **WHEN** Animations is Reduzidas and an answer streams
- **THEN** the composer shows a still ring and bloom, and nothing follows the pointer

#### Scenario: Animations off
- **WHEN** Animations is Desligadas and an answer streams
- **THEN** no ring or bloom is drawn round the composer

#### Scenario: The pointer is still
- **WHEN** nothing streams and the pointer does not move
- **THEN** nothing in the window animates and no script runs for the light

### Requirement: The light keeps text readable
High contrast and a request for reduced transparency SHALL show no light at all. Text, secondary and muted text SHALL keep at least 4.5:1 contrast on the worst stack of light in both glass themes.

#### Scenario: High contrast
- **WHEN** the person turns on high contrast in the glass material
- **THEN** there is no ambient, rim, hover light or glow

#### Scenario: Muted text on the worst stack
- **WHEN** the ambient light, the composer's glass, the bloom or a lit hovered row is under muted text
- **THEN** the text reaches at least 4.5:1 in the light and dark glass themes
