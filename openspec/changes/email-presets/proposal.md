## Why

Roadmap phase **R8 (Emagrecer)**, package R8.11, from report 03 §5 n.º 16 ("Proton Mail Bridge por omissão; IMAP/SMTP manuais" → "Botões Gmail / Outlook / iCloud / Outro; preencher servidores e portas; explicar 'palavra-passe de aplicação'") and report 03's finding that a small business owner with Gmail or Outlook cannot fill in IMAP and SMTP by hand. The Email connector's setup already starts on a neutral form (no longer on the Bridge), but the three providers most people use are missing.

## What Changes

- The Email setup dialog opens with a row of four buttons: **Gmail**, **Outlook**, **iCloud** and **Other**. Choosing Gmail, Outlook or iCloud fills in both servers, ports and encryption from the provider's official documentation; the fields stay editable.
- Each provider button shows one plain sentence about how it signs in: Gmail and iCloud need an app password (not the account password); Outlook.com requires Microsoft sign-in (OAuth2), which this connector does not support, so it will most likely refuse a password.
- **Other** keeps today's form: the provider list (IMAP/SMTP other, Proton Mail Bridge, Posteo, mailbox.org, Disroot) with blank servers for a new setup.
- A saved account reopens on the button (or list entry) its servers match.
- New strings in the five languages.

## Capabilities

### New Capabilities

- `connections/email-setup`: how the Email connector's setup dialog offers provider presets and what it says about their sign-in.

### Modified Capabilities

None.

## Impact

- Webview: `webview/pages/app/pages/email-presets.ts` (+ test), `webview/pages/app/pages/email-setup.ts`, `webview/styles/app/pages/pages.css`.
- `src-tauri/i18n/*.json`; plan row R8.11 and `track.md`.
- No Rust change: the connector's IMAP/SMTP code, the keychain and the connection test stay as they are.

## Out of scope

- OAuth2 (XOAUTH2) sign-in for Gmail or Outlook: the connector signs in with a password only. Adding OAuth needs a registered client per provider and is a separate decision.
- Discovering servers automatically (autoconfig, DNS SRV): it would make network calls the user did not ask for.
- Other providers as buttons (Yahoo, Fastmail, Proton): they stay in, or can be added to, the Other list.
- Settings or data migrations (none needed).
