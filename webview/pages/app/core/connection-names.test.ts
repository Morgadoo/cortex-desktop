import assert from 'node:assert/strict';
import test from 'node:test';
import { byConnection, connectionName, connectionPurpose, connectionSearchText, notReady } from './connection-names';
import { load } from './i18n';

test("the app's own connections have everyday names, and the others keep theirs", () => {
  const files = { id: 'filesystem', display_name: 'Filesystem' };
  assert.equal(connectionName(files), 'Files');
  assert.equal(connectionPurpose(files), 'Read and change files in the folders you share.');
  const own = { id: 'mcp-notes', display_name: 'My notes', description: 'Team notes' };
  assert.equal(connectionName(own), 'My notes');
  assert.equal(connectionPurpose(own), 'Team notes');
  assert.equal(connectionPurpose({ id: 'mcp-x', display_name: 'X' }), null);
});

test('connections keep one order, whatever order the engine lists them in', () => {
  const list = ['mcp-z', 'bash', 'mcp-a', 'email', 'filesystem', 'browser'].map((id) => ({ id, display_name: id }));
  const order = (from: typeof list) => [...from].sort(byConnection).map((c) => c.id);
  assert.deepEqual(order(list), ['filesystem', 'browser', 'email', 'bash', 'mcp-a', 'mcp-z']);
  assert.deepEqual(order([...list].reverse()), order(list));
});

test('a connection is found by the name on screen and by its original one', () => {
  load({ Commands: 'Comandos' }, 'pt');
  const text = connectionSearchText({ id: 'bash', display_name: 'Shell' });
  assert.ok(text.includes('comandos') && text.includes('shell'), text);
  load({}, 'en');
});

test('what is missing is said in the words of the page, and an unknown reason as it came', () => {
  assert.equal(notReady('Add folders first'), 'Share a folder first.');
  assert.equal(notReady('Secure storage is unavailable'), 'Secure storage is unavailable');
});
