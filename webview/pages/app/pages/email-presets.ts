/** Mail servers the Email connector's setup fills in, and which one a saved account uses. */
import type { EmailAccount } from '../core/api';

export type Security = 'tls' | 'start_tls';

export interface Preset {
  id: string;
  label: string;
  hint: string;
  imap: [host: string, port: number, security: Security];
  smtp: [host: string, port: number, security: Security];
}

/** Servers people commonly use, filled in for them; "Other" leaves every field open. */
const BRIDGE: Preset = {
  id: 'bridge',
  label: 'Proton Mail Bridge (this device)',
  hint: 'Install and sign in to Proton Mail Bridge, then copy the username, password and ports from your account’s Mailbox details. Use the Bridge password, not your Proton password.',
  imap: ['127.0.0.1', 1143, 'start_tls'],
  smtp: ['127.0.0.1', 1025, 'start_tls'],
};

export const OTHER_SERVER: Preset = {
  id: 'other',
  label: 'Other server',
  hint: 'Your own or your provider’s IMAP and SMTP servers. Connections are always encrypted; a server’s certificate must be trusted by this system unless it is on this device (127.0.0.1).',
  imap: ['', 993, 'tls'],
  smtp: ['', 465, 'tls'],
};

export const EMAIL_PRESETS: Preset[] = [
  BRIDGE,
  { id: 'posteo', label: 'Posteo', hint: 'Sign in with your Posteo address and password.', imap: ['posteo.de', 993, 'tls'], smtp: ['posteo.de', 465, 'tls'] },
  { id: 'mailbox-org', label: 'mailbox.org', hint: 'Sign in with your mailbox.org address and password.', imap: ['imap.mailbox.org', 993, 'tls'], smtp: ['smtp.mailbox.org', 465, 'tls'] },
  { id: 'disroot', label: 'Disroot', hint: 'Sign in with your Disroot username and password.', imap: ['disroot.org', 993, 'tls'], smtp: ['disroot.org', 465, 'tls'] },
  OTHER_SERVER,
];

/** The preset an existing setup matches, so the dialog reopens on it. */
export function presetFor(account: EmailAccount | undefined): Preset {
  if (!account) return BRIDGE;
  return EMAIL_PRESETS.find((p) => p !== OTHER_SERVER && p.imap[0] === account.imap_host && p.smtp[0] === account.smtp_host) ?? OTHER_SERVER;
}
