/** Settings that could not be read count as Private on: the window says so, never that it is off. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { byTag, installFakeDom } from '../../../testing/fake-dom';

installFakeDom();
let unreadable = true;
let on = true;
let search = false;
const invoke = async (name: string) => (name === 'chat_model_profiles' ? { settings: { private: on, privateWebSearch: search }, unreadable, local: [], cloud: [], here: [], localModels: [], cloudModels: [] } : []);
Object.assign(globalThis, { window: { __TAURI__: { core: { invoke } }, setTimeout, addEventListener: () => undefined } });
const { privacySummary } = await import('./service-summary');

test('the Private setting says why it is on when the settings could not be read', async () => {
  const drawn = async () => {
    const card = privacySummary();
    await new Promise((done) => setTimeout(done, 5));
    return card;
  };
  const card = await drawn();
  assert.notEqual(byTag(card, 'input')[0]!.getAttribute('checked'), null);
  assert.match(card.textContent!, /could not read your model settings, so Private is on/);
  // A file that waits for the person is not replaced by turning it off.
  assert.match(card.textContent!, /If files wait .*decide there first/);
  unreadable = false;
  assert.ok(!(await drawn()).textContent!.includes('could not read'));
});

test('only with Private on is nothing else said to leave', async () => {
  search = true;
  const said = async () => {
    const card = privacySummary();
    await new Promise((done) => setTimeout(done, 5));
    return card.textContent!.includes('Nothing else leaves');
  };
  assert.equal(await said(), true);
  on = false;
  assert.equal(await said(), false);
});
