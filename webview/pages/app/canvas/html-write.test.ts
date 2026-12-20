/** HTML preview eligibility. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { htmlWrite } from './app-files';

test('only successful HTML file writes offer an interactive card', () => {
  const part = { name: 'filesystem__fs_write', arguments: { path: 'game/index.HTML', content: '<canvas></canvas>' }, output: 'ok' };
  assert.deepEqual(htmlWrite(part), { title: 'index.HTML', content: part.arguments.content });
  assert.equal(htmlWrite({ ...part, output: null }), null);
  assert.equal(htmlWrite({ ...part, isError: true }), null);
  assert.equal(htmlWrite({ ...part, arguments: { ...part.arguments, path: 'game.html.txt' } }), null);
});
