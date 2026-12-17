## Context

`email-setup.ts` (page layer, `webview/pages/app/pages/`) builds the Email connector's dialog: a **Provider** select, two server rows (host, port, TLS or STARTTLS), username, password (to the system keychain) and sender address. `email-presets.ts` lists the select's entries; the first, "IMAP/SMTP (other)", leaves the hosts blank and is where a new setup starts (commit a5825cf6). Saving tests both servers with the password (`tools/connectors/email/transport.rs`, `client.login`), so a wrong preset or a refused password shows as an error in the dialog, never as a silent failure.

The connector signs in only with a username and password (IMAP `LOGIN`, SMTP `AUTH`); there is no OAuth2.

## Goals / Non-Goals

**Goals:** four buttons, Gmail, Outlook, iCloud and Other; a button fills in the fields (the plan's check, by test); each provider's sign-in requirement in one honest sentence; Other unchanged.

**Non-Goals:** OAuth2; autodiscovery; changing the Rust connector; more provider buttons.

## Decisions

### D1. Servers, from each provider's official page (checked 2026-12-17)

| Button | IMAP | SMTP | Source |
|---|---|---|---|
| Gmail | `imap.gmail.com` 993, TLS | `smtp.gmail.com` 465, TLS | https://developers.google.com/workspace/gmail/imap/imap-smtp (IMAP 993 implicit TLS; SMTP 465 implicit TLS or 587 STARTTLS) |
| Outlook | `outlook.office365.com` 993, TLS | `smtp-mail.outlook.com` 587, STARTTLS | https://support.microsoft.com/en-us/office/pop-imap-and-smtp-settings-for-outlook-com-d088b986-291d-42b8-9564-9c414e2aa040 |
| iCloud | `imap.mail.me.com` 993, TLS | `smtp.mail.me.com` 587, STARTTLS | https://support.apple.com/en-us/102525 |

Gmail offers 465 and 587; 465 (implicit TLS) is chosen because it matches the other presets and needs no upgrade step. Outlook and iCloud document only 587 with STARTTLS, which the connector supports.

### D2. What each provider says about signing in

- **Gmail** needs an app password: Google's page https://support.google.com/mail/answer/185833 says creating one requires 2-Step Verification, and some work, school or Advanced Protection accounts cannot create one. Hint: "Gmail needs an app password, which you create in your Google Account once 2-Step Verification is on; your usual password won't work."
- **iCloud** needs an app-specific password (https://support.apple.com/en-us/102525, "Generate an app-specific password"). Hint: "iCloud Mail needs an app-specific password, which you create in your Apple Account settings; your Apple Account password won't work."
- **Outlook.com** states "Outlook.com requires the use of Modern Auth / OAuth2" on the settings page above. The connector has no OAuth2, so the hint does not promise it works: "Outlook.com requires Microsoft sign-in (OAuth2), which this connector doesn't support yet, so it will most likely refuse your password." The button stays, because the plan asks for it, the servers are right, and some Microsoft 365 work accounts still allow password sign-in when their administrator permits it; the connection test shows the provider's refusal if not.

### D3. Buttons above the form; Other reveals today's list

A segmented control (`.segmented` / `.seg`, the existing token-based style) with the four buttons replaces the Provider label's select at the top. Gmail, Outlook and iCloud fill both server rows and show their hint; the Provider select is hidden. **Other** shows the select exactly as today (IMAP/SMTP other first, then Proton Mail Bridge, Posteo, mailbox.org, Disroot) with its hint, and for a new setup the blank servers. The buttons are `type="button"` with `aria-pressed`. A saved account reopens on the button whose servers match it; otherwise on Other with the matching list entry, as today (`presetFor`).

Choosing a button always refills the servers, as choosing a select entry does today: the user picked a provider, so its servers are what they asked for. Username, password and sender address are never touched.

No setting is added: the only alternative behaviours (keep typed servers, hide Outlook) are worse defaults with no user asking for them, and the fields stay editable after a fill.

### D4. Data

`email-presets.ts` gains `PROVIDER_BUTTONS` (Gmail, Outlook, iCloud), each a `Preset` with the same shape; `presetFor` searches both lists. Labels "Gmail", "Outlook", "iCloud" are brand names and are not translated; "Other" and the hints are.

### Layers, platforms, safety

Both files are in the page layer; no new imports across layers. Nothing new runs commands, reads files or calls the network: the servers are contacted only when the user presses Connect, as today. Works the same on Linux, macOS and Windows (webview only).

## Risks / Trade-offs

- Providers change servers or policies. Mitigation: sources are listed here; a wrong value surfaces as a failed connection test, and the fields are editable.
- An Outlook button that will often fail. Mitigation: the hint says so in plain words before the user types a password.
