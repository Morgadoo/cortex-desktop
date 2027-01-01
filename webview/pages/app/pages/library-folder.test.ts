/** A mirrored folder that is no longer read never says that it is in step. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { byTag, installFakeDom } from '../../../testing/fake-dom';

installFakeDom();
Object.assign(globalThis, { window: { __TAURI__: { core: { invoke: async () => [] } }, setTimeout, addEventListener: () => undefined } });
const { folderPlace, folderState, leftOut } = await import('./libraries');

test('a folder with a link in its place says what to do instead of when it synced', () => {
  const lib = { syncedAt: new Date().toISOString(), notRead: ['/notes'] };
  const said = folderState(lib, '/notes').textContent!;
  assert.match(said, /No longer updated.*Choose the folder again/);
  assert.ok(!/synced/.test(said));
  assert.match(folderState(lib, '/other').textContent!, /^synced /);
});

test('each folder that is no longer read is named beside what to do', () => {
  const lib = { notRead: ['/a/notes', '/b/notes'] };
  for (const folder of lib.notRead) {
    const row = folderPlace(lib, folder);
    assert.equal(byTag(row, 'bdi')[0]!.textContent, folder);
    assert.match(row.textContent!, /No longer updated/);
  }
});

test('links that were left out are named on the page', () => {
  assert.match(leftOut(['a/shortcut'])!.textContent!, /1 link leads outside.*a\/shortcut/);
  assert.equal(leftOut([]), null);
  assert.equal(leftOut(undefined), null);
});
