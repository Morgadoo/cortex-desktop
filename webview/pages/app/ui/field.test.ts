import assert from 'node:assert/strict';
import test from 'node:test';
import { byTag, installFakeDom } from '../../../testing/fake-dom';
import { fieldLabel } from './field';
import { h } from './h';
import { field, switchInput } from './ui';

// Node has no DOM. Exercise the factory's markup; native activation needs a webview.
installFakeDom();
const occupied = new Set<string>();
Object.assign(document, { getElementById: (id: string) => (occupied.has(id) ? h('div', { id }) : null) });

test('generated field IDs skip elements already in the document', () => {
  const first = h('input');
  field('Port', first);
  const next = Number(first.getAttribute('id')!.split('-').pop()) + 1;
  occupied.add(`cortex-field-${next}`);
  const second = h('input');
  field('Port', second);
  assert.equal(second.getAttribute('id'), `cortex-field-${next + 1}`);
});

test('repeated labels target distinct native controls and their own hints', () => {
  const ids = new Set<string>();
  for (const tag of ['input', 'input', 'select', 'textarea'] as const) {
    const control = h(tag);
    const row = field('Port', control, 'Server port');
    const controlId = control.getAttribute('id');
    const hintId = byTag(row, 'small')[0]!.getAttribute('id');
    assert.ok(controlId && hintId);
    assert.equal(byTag(row, 'label')[0]!.getAttribute('for'), controlId);
    assert.equal(control.getAttribute('aria-describedby'), hintId);
    ids.add(controlId);
    ids.add(hintId);
  }
  assert.equal(ids.size, 8);
});

test('preserves caller IDs, explicit names and existing descriptions without duplicating hints', () => {
  const input = h('input', { id: 'login', 'aria-label': 'Account', 'aria-describedby': 'policy error' });
  const hint = h('small', { id: 'help' });
  field('Username', input, hint);
  const row = field('Username', input, hint);
  assert.equal(byTag(row, 'label')[0]!.getAttribute('for'), 'login');
  assert.equal(input.getAttribute('aria-label'), 'Account');
  assert.equal(input.getAttribute('aria-describedby'), 'policy error help');
});

test('a composite gets a group name and description without changing its children or trailing actions', () => {
  const child = h('select', { 'aria-labelledby': 'preset' });
  const group = h('div', {}, h('button'), child);
  const action = h('a');
  const row = field('Provider', group, 'Choose a server', action);
  const name = byTag(row, 'span')[0]!;
  assert.equal(byTag(row, 'a')[0], action);
  assert.equal(name.textContent, 'Provider');
  assert.ok(name.getAttribute('id'));
  assert.equal(group.getAttribute('role'), 'group');
  assert.equal(group.getAttribute('aria-labelledby'), name.getAttribute('id'));
  assert.equal(group.getAttribute('aria-describedby'), byTag(row, 'small')[0]!.getAttribute('id'));
  assert.equal(child.getAttribute('aria-labelledby'), 'preset');
  assert.equal(child.getAttribute('aria-describedby'), null);
});

test('Learning switches use visible labels and separate descriptions', () => {
  const control = switchInput(false, () => undefined);
  const hint = h('small', {}, 'Details');
  const label = fieldLabel('Review my knowledge weekly', control, hint);
  assert.equal(label.tagName, 'label');
  assert.equal(label.textContent, 'Review my knowledge weekly');
  assert.ok(control.getAttribute('id') && hint.getAttribute('id'));
  assert.equal(label.getAttribute('for'), control.getAttribute('id'));
  assert.equal(control.getAttribute('aria-describedby'), hint.getAttribute('id'));
});

test('a named composite keeps its own role and accessible name', () => {
  const group = h('div', { role: 'radiogroup', 'aria-label': 'Server type' });
  field('Provider', group);
  assert.equal(group.getAttribute('role'), 'radiogroup');
  assert.equal(group.getAttribute('aria-label'), 'Server type');
  assert.equal(group.getAttribute('aria-labelledby'), null);
});
