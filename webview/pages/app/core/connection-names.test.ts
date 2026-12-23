import assert from 'node:assert/strict';
import test from 'node:test';
import { connectionName, connectionPurpose, connectionSearchText } from './connection-names';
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

test('a connection is found by the name on screen and by its original one', () => {
  load({ Commands: 'Comandos' }, 'pt');
  const text = connectionSearchText({ id: 'bash', display_name: 'Shell' });
  assert.ok(text.includes('comandos') && text.includes('shell'), text);
  load({}, 'en');
});
