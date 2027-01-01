/** The closed line of a command says that it failed, and says nothing of one that only answered "no". */
import assert from 'node:assert/strict';
import test from 'node:test';
import { all, byClass, FakeElement, installFakeDom } from '../../../testing/fake-dom';
import type { Part } from '../core/api';

installFakeDom();
Object.assign(globalThis, {
  addEventListener: () => {},
  removeEventListener: () => {},
  matchMedia: () => ({ matches: false, addEventListener: () => {} }),
  window: globalThis,
  HTMLElement: FakeElement,
  Element: FakeElement,
  localStorage: { getItem: () => null, setItem: () => {} },
});
Object.assign(document, { addEventListener: () => {}, querySelector: () => null, querySelectorAll: () => [], body: new FakeElement('body'), nodeType: 9, implementation: {} });
Object.assign(FakeElement.prototype, {
  querySelector(this: FakeElement, selector: string) {
    const name = selector.split('.').pop()!.trim();
    return all(this.childNodes).find((el) => el.classList.contains(name) || el.tagName === name) ?? null;
  },
});
Object.defineProperty(FakeElement.prototype, 'childElementCount', {
  get(this: FakeElement) {
    return this.childNodes.length;
  },
});

const command = (callId: string, report: object): Part => ({ kind: 'tool', callId, name: 'bash__run', arguments: { command: 'make' }, output: JSON.stringify({ stdout: '', stderr: '', ...report }), isError: false }) as unknown as Part;

/** The badges of the line, which is the summary; the ones that show only while it is closed are marked. */
async function line(...parts: Part[]) {
  const { renderGroup } = await import('./transcript');
  const group = renderGroup(
    parts,
    parts.map((_, i) => i),
    false,
    'chat:0',
    0
  ) as unknown as FakeElement;
  const summary = all(group).find((el) => el.tagName === 'summary')!;
  return byClass(summary, 'step-badge').map((el) => `${el.textContent}${el.classList.contains('when-closed') ? ' (closed)' : ''}`);
}

test('a command that failed says so without being opened', async () => {
  assert.deepEqual(await line(command('a', { exit_code: 2, stderr: 'no rule' })), ['Failed (closed)']);
  assert.deepEqual(await line(command('b', { exit_code: null, timed_out: true })), ['Failed (closed)']);
  assert.deepEqual(await line(command('c', { exit_code: 0 })), []);
  assert.deepEqual(await line(command('d', { exit_code: 1 })), [], 'grep without a match');
});

test('of several commands the line counts the ones that failed', async () => {
  const [bad, none, good] = [command('e', { exit_code: 2, stderr: 'x' }), command('f', { exit_code: 1 }), command('g', { exit_code: 0 })];
  assert.deepEqual(await line(bad, none, good), ['1 step failed']);
  assert.deepEqual(await line(none, good), []);
});
