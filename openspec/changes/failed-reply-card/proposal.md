## Why

R8.49, continuous improvement of the interface. A reply that fails is a moment to say one thing and offer one way on. In the real app the card had three buttons of two heights beside the text, which was squeezed into 314 px, and "Use another model" answered a click with nothing at all: with two servers on this computer that take 1.8 seconds to answer, the list came after 11.7 seconds and four requests. The composer's model menu took 6 seconds for the same reason.

## What Changes

- The card's text has the card's whole width. What to do about it is one row under it, with the main action first: another model when that can help, "Continue" otherwise. "Copy details" moves under Details, next to what it copies. The cards for a reply that stopped or reached its limit have the same row.
- "Use another model" and the composer's model menu open at once with what the window already knows. Who answers on this computer is asked once meanwhile, shared by everyone who asks at that moment, and the menu changes only if the answer does. Before anything is known, the menu says that it is looking.
- The engine asks the servers on this computer at the same time instead of one after the other.

Out of scope: which failures offer another model, which models are offered, the two seconds a server has to answer, and the approval cards.

## Capabilities

### Modified Capabilities
- `chat/model-recovery`: how the card is laid out and how its list opens.

## Impact

`webview/pages/app/chat` (failure card, model menu), `src-tauri/src/chat/models/providers.rs`, two new strings in five languages. No new request, setting or stored data: the same local servers are asked, less often. The same on Linux, macOS and Windows.
