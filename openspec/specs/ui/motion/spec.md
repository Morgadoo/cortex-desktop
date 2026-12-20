# ui/motion Specification

## Purpose

Keep transitions consistent across surfaces and respect the person’s animation preferences.

## Requirements

### Requirement: Motion comes from tokens
Durations and easing curves in the app's stylesheet SHALL come from the motion tokens in `tokens.css` (`--dur-fast` 120 ms, `--dur` 180 ms, `--dur-slow` 260 ms, `--dur-text` 400 ms, `--ease`, `--ease-out`, `--ease-drawer`, `--motion-distance`), and each `@keyframes` name SHALL be defined once in the app's stylesheet.

#### Scenario: One definition per keyframes name
- **WHEN** the app's stylesheets are read
- **THEN** no `@keyframes` name is defined twice and the motion tokens exist in `tokens.css`

### Requirement: The Animations setting
Appearance SHALL offer, at the advanced level, "Animations" with Automático (the default, which follows the system), Completas, Reduzidas and Desligadas. Reduced SHALL keep fades of at most 150 ms without movement and without the streamed-text fade; off SHALL use no duration at all. A loop (spinner, dots, shimmer, pulse) SHALL show a static, readable state when motion is reduced or off.

#### Scenario: Automático with the system asking for less motion
- **WHEN** the setting is Automático and the system asks for reduced motion
- **THEN** the window applies the reduced level

#### Scenario: Off
- **WHEN** the person chooses Desligadas
- **THEN** menus, dialogs and toasts appear and leave at once, and a running step shows its icon still

### Requirement: Floating surfaces leave as they came
Dialogs, menus and toasts SHALL leave with a short fade (about 70 % of their entry) before they are removed, and a surface that is leaving SHALL no longer take keys or clicks. The toast SHALL enter by rising, centred, without moving sideways.

#### Scenario: A toast
- **WHEN** a toast appears and then times out
- **THEN** it rises into place centred at the bottom without any horizontal movement, and fades out before it is removed

#### Scenario: Closing a dialog with Escape
- **WHEN** the person presses Escape in a dialog
- **THEN** the dialog fades out, focus returns where it was, and a second Escape goes to what is behind it
