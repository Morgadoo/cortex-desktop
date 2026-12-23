import assert from 'node:assert/strict';
import test from 'node:test';
import { DownloadGate, downloadOf, releaseFocusFor } from './app-download-protocol';

test('only a name and bytes are a download', () => {
  const bytes = new ArrayBuffer(2);
  assert.deepEqual(downloadOf({ name: 'a.csv', bytes, id: 'x' }), { name: 'a.csv', bytes });
  for (const other of [null, { name: 'a' }, { name: 1, bytes }, { name: 'a', bytes: 'text' }]) assert.equal(downloadOf(other), null);
});

test('each dialog needs a click of its own, one at a time', () => {
  let active = false;
  const gate = new DownloadGate(() => active);
  const waiting: (() => void)[] = [];
  const later = (check: () => void) => void waiting.push(check);
  assert.equal(gate.take(), false, 'no click, no dialog');
  active = true;
  assert.equal(gate.take(), true);
  assert.equal(gate.take(), false, 'one at a time');
  gate.done(later);
  assert.equal(gate.take(), false, 'the same click opens no other');
  active = false;
  waiting.shift()!();
  active = true;
  assert.equal(gate.take(), true, 'a new click does');
});

/** A button in a window with or without the focus; `stubborn` keeps it on `blur()` until the window is focused, as WebKitGTK 2.52 does. */
function handOver({ stubborn = false, focusedWindow = true, hover = true }) {
  const calls: string[] = [];
  const leave: (() => void)[] = [];
  class Control {
    matches = () => false;
    focus = () => void (page.activeElement = this);
    blur() {
      calls.push('blur');
      if (!stubborn || calls.includes('window.focus')) page.activeElement = page.body;
    }
  }
  const page = { body: {}, activeElement: {} as unknown, hasFocus: () => focusedWindow };
  const button = new Control();
  page.activeElement = button;
  const names = ['document', 'window', 'HTMLElement'] as const;
  const before = names.map((name) => Object.getOwnPropertyDescriptor(globalThis, name));
  const stubs = [page, { focus: () => void calls.push('window.focus') }, Control];
  names.forEach((name, i) => Object.defineProperty(globalThis, name, { value: stubs[i], configurable: true }));
  try {
    releaseFocusFor({ matches: () => hover, addEventListener: (_: string, run: () => void) => leave.push(run) } as unknown as HTMLIFrameElement);
    const released = page.activeElement === page.body;
    leave.forEach((run) => run());
    return { calls, released, givenBack: page.activeElement === button };
  } finally {
    names.forEach((name, i) => (before[i] ? Object.defineProperty(globalThis, name, before[i]) : delete (globalThis as Record<string, unknown>)[name]));
  }
}

test('the focus is let go also where blur alone does not do it, and given back', () => {
  assert.deepEqual(handOver({}).calls, ['blur'], 'where blur works nothing else is done');
  assert.deepEqual(handOver({ stubborn: true }), { calls: ['blur', 'window.focus', 'blur'], released: true, givenBack: true });
  assert.deepEqual(handOver({ stubborn: true, focusedWindow: false }).calls, ['blur'], 'a window in the background is left there');
  assert.deepEqual(handOver({ hover: false }).calls, [], 'nothing while the pointer is elsewhere');
});
