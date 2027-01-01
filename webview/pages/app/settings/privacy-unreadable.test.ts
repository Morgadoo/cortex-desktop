/** Privacy settings that could not be read count as the stricter ones: the card says so. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { byTag, installFakeDom } from '../../../testing/fake-dom';

installFakeDom();
let unreadable = true;
const invoke = async (name: string) => (name === 'chat_get_privacy' ? { enabled: unreadable, defaultClassification: 'confidential', unreadable } : []);
Object.assign(globalThis, { window: { __TAURI__: { core: { invoke } }, setTimeout, addEventListener: () => undefined } });
const { privacyCard } = await import('./permissions');

test('the privacy filter says why it is on when its settings could not be read', async () => {
  const drawn = async () => {
    const card = privacyCard();
    await new Promise((done) => setTimeout(done, 5));
    const why = byTag(card, 'p').find((p) => /could not read these settings/.test(p.textContent!));
    return { on: (byTag(card, 'input')[0] as unknown as HTMLInputElement).checked, why: why as unknown as HTMLElement };
  };
  const first = await drawn();
  assert.ok(first.on && !first.why.hidden);
  assert.match(first.why.textContent!, /If files wait .*decide there first/);
  unreadable = false;
  const second = await drawn();
  assert.ok(!second.on && second.why.hidden);
});
