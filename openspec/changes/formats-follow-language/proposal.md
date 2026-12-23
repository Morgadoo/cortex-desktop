## Why

R8.49, continuous improvement of the interface. With the interface in Portuguese, a reply said "11:42 PM", the footer "$0.00 este mês" next to a widget's "21,00 €", and the chat's total "$0.0000". About 45 places wrote a time, a date, a number or a price, each choosing its own language: most took the web engine's, which follows the computer and not the interface, and prices were glued to a dollar sign in English.

## What Changes

- Times, dates, numbers, sizes and prices are written as the interface's language writes them, in one place that the whole interface uses.
- The computer's region counts when it speaks the interface's language (Brazil's dates for a Portuguese interface in Brazil).
- 12 or 24 hours follow the choice in the desktop's settings; without one, what is usual in the computer's region; without that, the language.
- Prices keep their currency and take the language's order and separators ("1,20 $"). A cost under one cent says so ("< 0,01 $") instead of "$0.00" or "$0.0000".
- Prices inside sentences the engine writes are rewritten the same way when the sentence is translated.

Out of scope: converting prices to another currency, a setting of its own for the clock, dates inside notes that have a format chosen by the person, and what models write in their replies.

## Capabilities

### Modified Capabilities
- `i18n/app-content`: how times, dates, numbers and prices are written.
- `shell/home-and-footer`: the footer's spend, in the language's own form.

## Impact

A new module `webview/pages/app/core/locale.ts`, its callers, the translation layer, and one read-only command that returns the region and the clock's hours from this computer's environment and desktop settings. Nothing is stored or sent. The desktop's choice is read on Linux; macOS and Windows use the region or the language until they are worked on.
