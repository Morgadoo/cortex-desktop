## MODIFIED Requirements

### Requirement: Email setup offers provider buttons

The Email connector's setup dialog SHALL show four buttons, Gmail, Outlook, iCloud and Other, and a new setup SHALL open on Gmail. Choosing Gmail, Outlook or iCloud SHALL fill in the IMAP and SMTP servers, ports and encryption from that provider's official documentation, and the fields SHALL stay editable. Choosing Other SHALL show the list of other servers (IMAP/SMTP other, Proton Mail Bridge, Posteo, mailbox.org, Disroot), with the servers blank until one is chosen.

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
- **WHEN** the user opens a new Email setup and chooses Other
- **THEN** the server list shows "IMAP/SMTP (other)" and both server names are blank

#### Scenario: A saved account reopens on its provider
- **WHEN** the user reopens the setup of an account whose servers are iCloud's
- **THEN** the iCloud button is chosen and its servers are shown

#### Scenario: A new account
- **WHEN** the user opens the setup with no account saved
- **THEN** Gmail is chosen, the form asks for the email address and the app password, and no server field shows
