## Why

R3.31 addresses the 20 December owner test, findings F37–F44. A greeting obscured the real request in history, output wrapped into narrow columns and interface translation changed model text.

## What Changes

Isolate stream layout, retitle greeting chats once, protect model text, keep confined tests automatic, shorten approval previews, add emoji fallbacks, clarify notification wording and handle optional startup failures quietly.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `chat/titles`: first substantive request.
- `ui/appearance`: stream layout, approval preview and emoji.
- `i18n/app-content`: model content and sound label.
- `permissions/approval-risk`: sandboxed tests.
- `models/profiles`: background errors.

## Impact

Shared desktop webview, chat engine, language catalogs and packaging notes. New providers, host privileges and font downloads are out of scope.
