/** Tests for the Email connector's server presets. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { EMAIL_PRESETS, OTHER_SERVER, presetFor } from './email-presets';
import type { EmailAccount } from '../core/api';

const account = (imap_host: string, smtp_host: string): EmailAccount => ({
  imap_host,
  imap_port: 993,
  smtp_host,
  smtp_port: 465,
  username: 'me',
  imap_security: 'tls',
  smtp_security: 'tls',
});

test('a new setup starts on Proton Mail Bridge on this device', () => {
  const preset = presetFor(undefined);
  assert.equal(preset.id, 'bridge');
  assert.deepEqual(preset.imap, ['127.0.0.1', 1143, 'start_tls']);
  assert.deepEqual(preset.smtp, ['127.0.0.1', 1025, 'start_tls']);
});

test('a saved account reopens on the preset its servers match', () => {
  assert.equal(presetFor(account('127.0.0.1', '127.0.0.1')).id, 'bridge');
  assert.equal(presetFor(account('imap.mailbox.org', 'smtp.mailbox.org')).id, 'mailbox-org');
  assert.equal(presetFor(account('mail.example.org', 'mail.example.org')), OTHER_SERVER);
  assert.equal(presetFor(account('imap.mailbox.org', 'mail.example.org')), OTHER_SERVER);
});

test('every preset is encrypted and names its servers', () => {
  for (const preset of EMAIL_PRESETS) {
    for (const [host, port, security] of [preset.imap, preset.smtp]) {
      assert.ok(port > 0 && port < 65536, preset.id);
      assert.ok(security === 'tls' || security === 'start_tls', preset.id);
      assert.ok(preset === OTHER_SERVER || host.length > 0, preset.id);
    }
  }
  assert.equal(new Set(EMAIL_PRESETS.map((p) => p.id)).size, EMAIL_PRESETS.length);
});
