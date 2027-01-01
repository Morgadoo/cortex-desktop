/** A mirrored folder that is no longer read never says that it is in step. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { byClass, byTag, FakeElement, installFakeDom } from '../../../testing/fake-dom';

installFakeDom();
// Where the notices go.
const body = new FakeElement('body');
Object.assign(document, { body, querySelector: () => byClass(body, 'toast')[0] ?? null, querySelectorAll: () => [] });
let answers: Record<string, unknown> = {};
const asked: [string, unknown][] = [];
const invoke = async (name: string, args: unknown) => {
  asked.push([name, args]);
  return answers[name] ?? [];
};
Object.assign(globalThis, { window: { __TAURI__: { core: { invoke } }, setTimeout, addEventListener: () => undefined } });
const { folderPlace, folderState, leftOut, LibrariesPage } = await import('./libraries');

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

test('once a folder is chosen again, only another one that is not read is said to need it', async () => {
  const report = { added: 1, updated: 0, removed: 0, errors: [], links: [] };
  const lib = { id: 'one', name: 'Garden', description: '', documents: [], folders: ['/a/notes', '/b/notes'], notRead: ['/a/notes', '/b/notes'] };
  const settle = () => new Promise((done) => setTimeout(done, 5));
  const chooseFirst = async (replaced: string[]) => {
    answers = { chat_list_libraries: [lib], chat_add_library_folder: { ...report, replaced }, chat_delete_library_folder: { ...report, replaced: [] } };
    const page = new LibrariesPage();
    await settle();
    byTag(page.el, 'button')
      .find((b) => b.textContent === 'Choose again')!
      .fire('click');
    await settle();
    return byClass(body, 'toast')[0]!.textContent!;
  };
  assert.equal(await chooseFirst(['/a/notes']), 'Synced: 1 added.');
  assert.deepEqual(asked.find(([name]) => name === 'chat_delete_library_folder')![1], { id: 'one', folder: '/a/notes' });
  assert.match(await chooseFirst(['/a/notes', '/b/notes']), /mirrored folder \/b\/notes/);
});

test('links that were left out are named on the page', () => {
  assert.match(leftOut(['a/shortcut'])!.textContent!, /1 link leads outside.*a\/shortcut/);
  assert.equal(leftOut([]), null);
  assert.equal(leftOut(undefined), null);
});
