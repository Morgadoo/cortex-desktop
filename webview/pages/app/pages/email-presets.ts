/**
 * Mail servers the Email connector's setup fills in, and which one a saved account uses. The
 * provider buttons' servers and sign-in notes come from each provider's own page, listed in
 * openspec/changes/email-presets/design.md (checked 2026-12-17).
 */
import type { EmailAccount } from '../core/api';

export type Security = 'tls' | 'start_tls';

export interface Preset {
  help?: string;
  id: string;
  label: string;
  hint: string;
  imap: [host: string, port: number, security: Security];
  smtp: [host: string, port: number, security: Security];
}

/** Servers some people use, filled in for them; "IMAP/SMTP (other)" leaves every field open. */
const BRIDGE: Preset = {
  id: 'bridge',
  label: 'Proton Mail Bridge (this device)',
  hint: 'Install and sign in to Proton Mail Bridge, then copy the username, password and ports from your account’s Mailbox details. Use the Bridge password, not your Proton password.',
  imap: ['127.0.0.1', 1143, 'start_tls'],
  smtp: ['127.0.0.1', 1025, 'start_tls'],
};

export const OTHER_SERVER: Preset = {
  id: 'other',
  label: 'IMAP/SMTP (other)',
  hint: 'Your own or your provider’s IMAP and SMTP servers. Connections are always encrypted; a server’s certificate must be trusted by this system unless it is on this device (127.0.0.1).',
  imap: ['', 993, 'tls'],
  smtp: ['', 465, 'tls'],
};

// Behind "Other server", whose list starts on the open form.
export const EMAIL_PRESETS: Preset[] = [
  OTHER_SERVER,
  BRIDGE,
  { id: 'posteo', label: 'Posteo', hint: 'Sign in with your Posteo address and password.', imap: ['posteo.de', 993, 'tls'], smtp: ['posteo.de', 465, 'tls'] },
  { id: 'mailbox-org', label: 'mailbox.org', hint: 'Sign in with your mailbox.org address and password.', imap: ['imap.mailbox.org', 993, 'tls'], smtp: ['smtp.mailbox.org', 465, 'tls'] },
  { id: 'disroot', label: 'Disroot', hint: 'Sign in with your Disroot username and password.', imap: ['disroot.org', 993, 'tls'], smtp: ['disroot.org', 465, 'tls'] },
];

/**
 * The providers most people use, one button each above the form. The connector signs in with a
 * password only, so each hint says what that provider accepts; Outlook.com's says it will
 * most likely refuse, rather than promise what doesn't work.
 */
export const PROVIDER_BUTTONS: Preset[] = [
  {
    id: 'gmail',
    help: 'https://myaccount.google.com/apppasswords',
    label: 'Gmail',
    hint: 'Gmail needs an app password, which you create in your Google Account once 2-Step Verification is on; your usual password won’t work.',
    imap: ['imap.gmail.com', 993, 'tls'],
    smtp: ['smtp.gmail.com', 465, 'tls'],
  },
  {
    id: 'outlook',
    help: 'https://account.live.com/proofs/manage/additional',
    label: 'Outlook',
    hint: 'Outlook.com requires Microsoft sign-in (OAuth2), which this connection doesn’t support yet, so it will most likely refuse your password.',
    imap: ['outlook.office365.com', 993, 'tls'],
    smtp: ['smtp-mail.outlook.com', 587, 'start_tls'],
  },
  {
    id: 'icloud',
    help: 'https://support.apple.com/102654',
    label: 'iCloud',
    hint: 'iCloud Mail needs an app-specific password, which you create in your Apple Account settings; your Apple Account password won’t work.',
    imap: ['imap.mail.me.com', 993, 'tls'],
    smtp: ['smtp.mail.me.com', 587, 'start_tls'],
  },
];

/**
 * The preset an existing setup matches, so the dialog reopens on it. A new one starts on Gmail, the
 * provider most people have: an address and a password, no server names (`settings-in-order` D5).
 */
export function presetFor(account: EmailAccount | undefined): Preset {
  if (!account) return PROVIDER_BUTTONS[0]!;
  return [...PROVIDER_BUTTONS, ...EMAIL_PRESETS].find((p) => p !== OTHER_SERVER && p.imap[0] === account.imap_host && p.smtp[0] === account.smtp_host) ?? OTHER_SERVER;
}

/**
 * Whether the saved password still serves `entered`: it was given for one account on one pair of
 * servers, and is never tried on another (`EmailConfig::signs_in_as` decides it in the app).
 */
export function keepsPassword(saved: EmailAccount, entered: Omit<EmailAccount, 'address'>): boolean {
  const host = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
  return host(saved.imap_host, entered.imap_host) && host(saved.smtp_host, entered.smtp_host) && (['imap_port', 'smtp_port', 'imap_security', 'smtp_security', 'username'] as const).every((k) => saved[k] === entered[k]);
}
