# chat/stop-reply Specification

## Purpose

How a person stops a streaming reply with the keyboard, and which part of the window answers Esc first.

## Requirements

### Requirement: Esc stops a streaming reply
While the open chat's reply is streaming, Esc SHALL stop it, the same as the stop button, when nothing else answers the key. While that stop is on its way, another Esc SHALL do nothing more to the reply. A hint "Esc to stop" SHALL show beside the stop button, and the button SHALL name the key for assistive technology.

#### Scenario: Stopping a long reply
- **WHEN** a reply is streaming and the person presses Esc in the message box
- **THEN** the reply stops and what was written so far is kept

#### Scenario: A second Esc
- **WHEN** the person presses Esc again before the reply has ended
- **THEN** no second stop is sent

### Requirement: One order decides who answers Esc
Esc SHALL be answered by the first of: a handler that already took it (a field's own Esc such as the slash menu, a suggestion, Vim keys, an inline editor, or the palette clearing its text), an open menu, an open dialog (the command palette is one), a focused field other than the message box, the side panel when the focus is in it, the streaming reply, the side panel. Esc pressed twice SHALL still pause every agent acting on its machine (R6.6), whoever answered each Esc.

#### Scenario: Closing a menu during a reply
- **WHEN** a reply is streaming, the model menu is open and the person presses Esc
- **THEN** the menu closes and the reply goes on

#### Scenario: Closing the palette during a reply
- **WHEN** a reply is streaming, the command palette is open with an empty field and the person presses Esc
- **THEN** the palette closes and the reply goes on

#### Scenario: Esc twice
- **WHEN** an agent acts on its machine and the person presses Esc twice within 600 ms
- **THEN** the agent pauses, as before this change

### Requirement: Esc to stop can be turned off
Settings → Shortcuts and keyboard (advanced) SHALL offer "Esc stops a reply", on by default; off, Esc SHALL leave the reply alone and the hint SHALL not show. The same card SHALL list Esc and Esc twice among the shortcuts.

#### Scenario: Turned off
- **WHEN** the setting is off and the person presses Esc while a reply streams
- **THEN** the reply goes on
