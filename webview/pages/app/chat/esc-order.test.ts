/**
 * Who answers Esc (U2-12): a field or menu that took it, an open menu, a dialog (the palette), a
 * focused field, the side panel with the focus in it, the streaming reply, then the side panel.
 * Esc twice still pauses the agents' machines (R6.6) whoever answered each Esc.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { escTwice } from '../pages/machine-control-model';
import { type EscState, escOwner } from './esc-order';

const base: EscState = { handled: false, menuOpen: false, dialogOpen: false, focus: 'other', panelOpen: false, streaming: true, stopsReply: true };
const owner = (over: Partial<EscState>) => escOwner({ ...base, ...over });

test('a streaming reply stops on Esc from the message box or the conversation', () => {
  assert.equal(owner({}), 'stream');
  assert.equal(owner({ streaming: false }), 'none');
});

test('the order: taken, menu, dialog or palette, field, panel with focus, stream, panel', () => {
  // Everything at once: the first in the order answers.
  const all: Partial<EscState> = { handled: true, menuOpen: true, dialogOpen: true, focus: 'field', panelOpen: true };
  assert.equal(owner(all), 'handled');
  assert.equal(owner({ ...all, handled: false }), 'menu');
  assert.equal(owner({ ...all, handled: false, menuOpen: false }), 'dialog');
  assert.equal(owner({ ...all, handled: false, menuOpen: false, dialogOpen: false }), 'field');
  assert.equal(owner({ panelOpen: true, focus: 'panel' }), 'panel');
  assert.equal(owner({ panelOpen: true }), 'stream');
  assert.equal(owner({ panelOpen: true, streaming: false }), 'panel');
});

test('closing a menu, a dialog or the palette never stops the reply', () => {
  for (const over of [{ menuOpen: true }, { dialogOpen: true }, { handled: true }, { focus: 'field' as const }]) assert.notEqual(owner(over), 'stream', JSON.stringify(over));
});

test('a second Esc while the stop is on its way does nothing more', () => {
  // `stop-on-esc.ts` reports the chat being stopped as not streaming.
  assert.equal(owner({ streaming: false }), 'none');
});

test('with the setting off, Esc leaves the reply alone', () => {
  assert.equal(owner({ stopsReply: false }), 'none');
  assert.equal(owner({ stopsReply: false, panelOpen: true }), 'panel');
});

test('Esc twice still pauses the machines when the first Esc stopped a reply or closed a menu', () => {
  const twice = escTwice();
  // Esc 1 stops the reply, Esc 2 (within the gap) is the machines'.
  assert.equal(owner({}), 'stream');
  assert.equal(twice('Escape', 0), false);
  assert.equal(owner({ streaming: false }), 'none');
  assert.equal(twice('Escape', 200), true);
  // Esc 1 closes a menu: the reply goes on, and the count still runs.
  const again = escTwice();
  assert.equal(owner({ menuOpen: true }), 'menu');
  assert.equal(again('Escape', 0), false);
  assert.equal(again('Escape', 300), true);
});
