## Why

R8.49, continuous improvement of the interface, sixth round. Three things seen while using the app in Portuguese:

- With advanced options on, as in Code, the row under a reply has nine to twelve icons with no words. Without them it has four and "⋯". Nobody can tell twelve small icons apart, and the same reply looks different in Chat and in Code.
- The app says "tu", and in nine replies of one small model five said "você". The request did not say how to address the person.
- The search in Settings answered to English words. Of eighteen ordinary words typed in Portuguese ("gasto", "língua", "notificações", "calendário", "palavra-passe"…), fourteen found nothing. Thirteen settings had no search words in any of the five languages, the words for Connections existed in English only, a word without its accent did not match, and a sentence found nothing.

One more was found on the way: under "Current model", an outside service was followed by a shield and "Private (on this computer)". It is a link to the Private switch, but it reads as if the messages stayed on this computer.

## What Changes

- The row under a reply is the same in Chat, in Code and in every mode: Copy, Regenerate (last reply), Good, Bad and "⋯". Everything else is in "⋯", by name.
- The request says how to address the person in Portuguese ("tu") and German ("du"), as the app's own translations do, unless the person or their instructions use the other form. Spanish and French replies already follow the app, so nothing is said there.
- The Settings search ignores accents, knows ordinary words in the five languages for every setting and for Connections, and shows similar settings when nothing holds every word typed. The translation check fails when search words lack a translation.
- Fifteen texts shown when something is empty ("No description", "Nothing changed.", "Your answer is ready.") were in English in every language, because the catalogue took what follows `||` for a type. It now lists them, and they are translated.
- Under "Current model" the link says "Private is on" or "Private is off".

Out of scope: the order and grouping of Settings and Connections, which this round proposes separately.

## Capabilities

### Modified Capabilities
- `chat/simple-mode`: the row under a reply no longer depends on the mode.
- `settings/levels`: what the search in Settings understands.
- `settings/interface-language`: how a reply addresses the person.

## Impact

`webview/pages/app/chat` (the row), `webview/pages/app/settings` and `core/connections.ts` (the search), one sentence at the end of the request in `chat/turn/engine/prompt.rs`, five translations and `scripts/check-i18n.mjs`. No new setting and no action removed. The sentence adds about 35 tokens to a request in Portuguese or German. No difference between Linux, macOS and Windows.
