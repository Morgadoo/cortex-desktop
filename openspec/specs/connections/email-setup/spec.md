# connections/email-setup Specification

## Purpose

How the Email setup offers Gmail, Outlook and iCloud buttons that fill in the servers, and what each provider needs.

## Requirements

### Requirement: Email setup offers provider buttons

The Email connector's setup dialog SHALL show four buttons, Gmail, Outlook, iCloud and Other. Choosing Gmail, Outlook or iCloud SHALL fill in the IMAP and SMTP servers, ports and encryption from that provider's official documentation, and the fields SHALL stay editable. Choosing Other SHALL show the list of other servers (IMAP/SMTP other, Proton Mail Bridge, Posteo, mailbox.org, Disroot), and a new setup on Other SHALL leave the servers blank.

#### Scenario: Choosing Gmail
- **WHEN** the user opens a new Email setup and chooses Gmail
- **THEN** the IMAP server is `imap.gmail.com`, port 993, TLS, and the SMTP server is `smtp.gmail.com`, port 465, TLS

#### Scenario: Choosing Outlook
- **WHEN** the user chooses Outlook
- **THEN** the IMAP server is `outlook.office365.com`, port 993, TLS, and the SMTP server is `smtp-mail.outlook.com`, port 587, STARTTLS

#### Scenario: Choosing iCloud
- **WHEN** the user chooses iCloud
- **THEN** the IMAP server is `imap.mail.me.com`, port 993, TLS, and the SMTP server is `smtp.mail.me.com`, port 587, STARTTLS

#### Scenario: Other keeps the open form
- **WHEN** the user opens a new Email setup
- **THEN** Other is chosen, the server list shows "IMAP/SMTP (other)" and both server names are blank

#### Scenario: A saved account reopens on its provider
- **WHEN** the user reopens the setup of an account whose servers are iCloud's
- **THEN** the iCloud button is chosen and its servers are shown

### Requirement: Provider sign-in is stated plainly

A provider button SHALL show one sentence on how the provider accepts sign-in from this connector, which signs in with a password only. Gmail and iCloud SHALL say an app password is needed instead of the account password. Outlook SHALL say Outlook.com requires Microsoft sign-in (OAuth2), which the connector does not support, so a password will most likely be refused. The dialog SHALL NOT claim a provider works when its documentation says it refuses password sign-in.

#### Scenario: Gmail's hint
- **WHEN** the user chooses Gmail
- **THEN** the dialog says Gmail needs an app password and the usual password won't work

#### Scenario: Outlook's hint
- **WHEN** the user chooses Outlook
- **THEN** the dialog says Outlook.com requires Microsoft sign-in, which the connector does not support yet

### Requirement: Simple account fields
The three named providers SHALL ask only for address and app password by default with sign-in guidance.

#### Scenario: Custom server
- **WHEN** the person opens advanced settings or selects Other
- **THEN** server details remain editable
