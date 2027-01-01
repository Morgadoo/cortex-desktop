/** The classification of a memory: what counts, what the control says, and what it changes. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { byTag, installFakeDom } from '../../../testing/fake-dom';

installFakeDom();
const sent: unknown[] = [];
const invoke = async (name: string, args: unknown) => void sent.push([name, args]);
Object.assign(globalThis, { window: { __TAURI__: { core: { invoke } }, setTimeout, addEventListener: () => undefined } });
const { entryClassification, entryMenu, entryNow } = await import('./classification');

test('a chat makes an entry confidential and never more open', () => {
  assert.equal(entryNow({ classification: null, byChat: false }), 'internal');
  assert.equal(entryNow({ classification: 'public', byChat: true }), 'confidential');
  assert.equal(entryNow({ classification: 'restricted', byChat: true }), 'restricted');
  assert.equal(entryNow({ classification: 'confidential', byChat: false }), 'confidential');
});

/** Chooses `level` in the menu of `entry`. */
async function choose(entry: { classification: 'internal' | 'confidential' | null; byChat: boolean }, level: string) {
  let changed = 0;
  let closed = 0;
  const menu = entryMenu(
    { id: 'one', ...entry },
    () => void closed++,
    () => void changed++
  );
  byTag(menu, 'button')
    .find((b) => b.textContent === level)!
    .fire('click');
  await new Promise((done) => setTimeout(done, 5));
  assert.equal(closed, 1);
  return { said: byTag(menu, 'p')[0]!.textContent, changed, sent: sent.splice(0) };
}

test('what is confidential is marked', () => {
  const shown = (classification: 'confidential' | null, byChat: boolean) => entryClassification({ id: 'one', classification, byChat }, () => undefined);
  assert.match(shown('confidential', false)!.textContent!, /Confidential/);
  assert.match(shown(null, true)!.textContent!, /Confidential/);
  assert.equal(shown(null, false), null);
});

test('the person changes a confidential entry, also one that a chat made so', async () => {
  const call = ['chat_classify_entry', { id: 'one', classification: 'internal' }];
  const own = await choose({ classification: 'confidential', byChat: false }, 'Internal');
  assert.deepEqual([own.changed, own.sent], [1, [call]]);
  assert.match(own.said, /only a model here/);
  // Its chat may be gone: "Internal" is a choice and not what it is already.
  const byChat = await choose({ classification: null, byChat: true }, 'Internal');
  assert.deepEqual([byChat.changed, byChat.sent], [1, [call]]);
  assert.match(byChat.said, /the chat it came from/);
});
