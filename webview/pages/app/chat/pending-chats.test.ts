import assert from 'node:assert/strict';
import test from 'node:test';
import { addPending, dropPending, firstTitle, pendingChat, withPending } from './pending-chats';

const chat = (id: string, text = 'A question') => ({ id, text, projectId: null, workdir: null, agentId: null, model: 'openai/test-model' });
const ids = (list: { id: string }[]) => list.map((c) => c.id);

test('the first title is the first line, cut where the engine cuts it', () => {
  assert.equal(firstTitle('Que plantas aguentam sombra?\nTenho uma varanda.'), 'Que plantas aguentam sombra?');
  assert.equal(firstTitle('a'.repeat(48)), 'a'.repeat(48));
  assert.equal(firstTitle('a'.repeat(49)), `${'a'.repeat(47)}…`);
});

test('what the composer adds for the model is no title', () => {
  assert.equal(firstTitle('Use a canvas for this.\n\nA packing list'), 'A packing list');
  assert.equal(firstTitle('Use the "write-email" skill.\n\nThank the team'), 'Thank the team');
  assert.equal(firstTitle('> a quoted line\n> and another\n\nIs this right?'), 'Is this right?');
  assert.equal(firstTitle('<attachment name="a.txt">\nbody\n</attachment>\n\nSum this up'), 'Sum this up');
  assert.equal(firstTitle('<attachment name="a.txt">\nbody\n</attachment>'), '');
});

test('a new chat is listed until the stored list has it', () => {
  const stored = pendingChat(chat('old'));
  addPending(chat('new', 'Plan a trip'));
  const shown = withPending([stored]);
  assert.deepEqual(ids(shown), ['new', 'old']);
  assert.equal(shown[0]!.title, 'Plan a trip');
  assert.deepEqual(ids(withPending([pendingChat(chat('new')), stored])), ['new', 'old']);
  assert.equal(dropPending('new'), false, 'stored: nothing to take back');
  assert.deepEqual(ids(withPending([stored])), ['old']);
});

test('a message that was not taken leaves no chat behind', () => {
  addPending(chat('refused'));
  assert.equal(dropPending('refused'), true);
  assert.deepEqual(withPending([]), []);
});
