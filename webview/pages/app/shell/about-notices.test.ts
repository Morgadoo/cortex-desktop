/** The About screen carries the legal notices GPL-3.0 §5(d) asks for, and the credit to Lumo Desktop. */
import assert from 'node:assert/strict';
import test from 'node:test';
import pt from '../../../../src-tauri/i18n/pt.json';
import { LEGAL_NOTICES, SOURCE_URL, TRADEMARKS, UPSTREAM_URL } from './about-notices';

test('About shows a copyright line, no warranty, the licence and the credit', () => {
  const text = LEGAL_NOTICES.join('\n');
  assert.match(text, /Copyright © Proton AG/);
  assert.match(text, /ABSOLUTELY NO WARRANTY/);
  assert.match(text, /free software.*GNU General Public License, version 3/);
  assert.match(text, /Based on Lumo Desktop by Proton AG/);
});

test('About says where the source is and that Proton does not endorse Cortex', () => {
  assert.equal(SOURCE_URL, 'https://github.com/Morgadoo/cortex-desktop');
  assert.equal(UPSTREAM_URL, 'https://github.com/ProtonLumo/lumo-desktop');
  assert.match(TRADEMARKS, /not affiliated with or endorsed by Proton AG/);
});

test('In Portuguese the credit reads as the owner asked', () => {
  const translated = pt as Record<string, string>;
  assert.equal(translated['Based on Lumo Desktop by Proton AG.'], 'Baseado no Lumo Desktop, da Proton AG.');
  for (const line of [...LEGAL_NOTICES, TRADEMARKS]) assert.ok(translated[line], line);
});
