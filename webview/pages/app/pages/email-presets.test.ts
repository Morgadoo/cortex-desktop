/** Tests for the Email connector's server presets. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { EMAIL_PRESETS, OTHER_SERVER, type Preset, PROVIDER_BUTTONS, keepsPassword, presetFor } from './email-presets';
import type { EmailAccount } from '../core/api';

/** The provider buttons by id; fails the test if one is missing. */
function buttonsById(): Record<'gmail' | 'outlook' | 'icloud', Preset> {
  const find = (id: string) => {
    const preset = PROVIDER_BUTTONS.find((p) => p.id === id);
    assert.ok(preset, id);
    return preset;
  };
  return { gmail: find('gmail'), outlook: find('outlook'), icloud: find('icloud') };
}

const account = (imap_host: string, smtp_host: string): EmailAccount => ({
  imap_host,
  imap_port: 993,
  smtp_host,
  smtp_port: 465,
  username: 'me',
  imap_security: 'tls',
  smtp_security: 'tls',
});

test('a new setup starts on Gmail, and the other servers on the open form with none filled in', () => {
  assert.equal(presetFor(undefined).id, 'gmail');
  assert.equal(EMAIL_PRESETS[0], OTHER_SERVER);
  assert.deepEqual(OTHER_SERVER.imap, ['', 993, 'tls']);
  assert.deepEqual(OTHER_SERVER.smtp, ['', 465, 'tls']);
});

test('one-click providers offer app password help on their own sites only', () => {
  assert.deepEqual(
    PROVIDER_BUTTONS.map((p) => new URL(p.help!).hostname),
    ['myaccount.google.com', 'account.live.com', 'support.apple.com']
  );
  assert.ok(EMAIL_PRESETS.every((p) => !p.help));
});

test('Proton Mail Bridge on this device stays one of the choices', () => {
  const bridge = EMAIL_PRESETS.find((p) => p.id === 'bridge');
  assert.deepEqual(bridge?.imap, ['127.0.0.1', 1143, 'start_tls']);
  assert.deepEqual(bridge?.smtp, ['127.0.0.1', 1025, 'start_tls']);
});

test('a saved account reopens on the preset its servers match', () => {
  assert.equal(presetFor(account('127.0.0.1', '127.0.0.1')).id, 'bridge');
  assert.equal(presetFor(account('imap.mailbox.org', 'smtp.mailbox.org')).id, 'mailbox-org');
  assert.equal(presetFor(account('mail.example.org', 'mail.example.org')), OTHER_SERVER);
  assert.equal(presetFor(account('imap.mailbox.org', 'mail.example.org')), OTHER_SERVER);
});

test('every preset is encrypted and names its servers', () => {
  for (const preset of [...PROVIDER_BUTTONS, ...EMAIL_PRESETS]) {
    for (const [host, port, security] of [preset.imap, preset.smtp]) {
      assert.ok(port > 0 && port < 65536, preset.id);
      assert.ok(security === 'tls' || security === 'start_tls', preset.id);
      assert.ok(preset === OTHER_SERVER || host.length > 0, preset.id);
    }
  }
  const all = [...PROVIDER_BUTTONS, ...EMAIL_PRESETS];
  assert.equal(new Set(all.map((p) => p.id)).size, all.length);
});

test('the Gmail, Outlook and iCloud buttons fill in their providers’ documented servers', () => {
  const byId = buttonsById();
  assert.deepEqual(
    PROVIDER_BUTTONS.map((p) => p.label),
    ['Gmail', 'Outlook', 'iCloud']
  );
  assert.deepEqual(byId.gmail.imap, ['imap.gmail.com', 993, 'tls']);
  assert.deepEqual(byId.gmail.smtp, ['smtp.gmail.com', 465, 'tls']);
  assert.deepEqual(byId.outlook.imap, ['outlook.office365.com', 993, 'tls']);
  assert.deepEqual(byId.outlook.smtp, ['smtp-mail.outlook.com', 587, 'start_tls']);
  assert.deepEqual(byId.icloud.imap, ['imap.mail.me.com', 993, 'tls']);
  assert.deepEqual(byId.icloud.smtp, ['smtp.mail.me.com', 587, 'start_tls']);
});

test('each provider button says how it accepts sign-in, without promising a password works', () => {
  const byId = buttonsById();
  assert.match(byId.gmail.hint, /app password/);
  assert.match(byId.icloud.hint, /app-specific password/);
  assert.match(byId.outlook.hint, /OAuth2/);
  assert.match(byId.outlook.hint, /doesn’t support/);
});

test('a saved Gmail, Outlook or iCloud account reopens on its button', () => {
  assert.equal(presetFor(account('imap.gmail.com', 'smtp.gmail.com')).id, 'gmail');
  assert.equal(presetFor(account('outlook.office365.com', 'smtp-mail.outlook.com')).id, 'outlook');
  assert.equal(presetFor(account('imap.mail.me.com', 'smtp.mail.me.com')).id, 'icloud');
  assert.equal(presetFor(account('imap.gmail.com', 'smtp.mail.me.com')), OTHER_SERVER);
});

test('the saved password is asked for again when the server or the username changes', () => {
  const saved = account('imap.example.org', 'smtp.example.org');
  assert.ok(keepsPassword(saved, { ...saved, imap_host: 'IMAP.example.org' }));
  const changes = [{ imap_host: 'imap.other.org' }, { smtp_host: 'smtp.other.org' }, { imap_port: 143 }, { smtp_port: 25 }, { username: 'you' }, { smtp_security: 'start_tls' as const }];
  for (const change of changes) assert.ok(!keepsPassword(saved, { ...saved, ...change }), JSON.stringify(change));
});
