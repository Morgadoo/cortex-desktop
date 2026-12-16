import assert from 'node:assert/strict';
import test from 'node:test';
import { syncWindowTheme, windowTheme } from './window-theme';

const calls: [string, unknown][] = [];
let fail = false;
Object.assign(globalThis, {
  window: {
    __TAURI_INTERNALS__: {
      invoke: (command: string, args?: unknown) => {
        calls.push([command, args]);
        return fail ? Promise.reject(new Error('denied')) : Promise.resolve();
      },
    },
  },
});

test('a chosen theme sets the window theme; system leaves it to the OS', () => {
  assert.equal(windowTheme('dark'), 'dark');
  assert.equal(windowTheme('light'), 'light');
  assert.equal(windowTheme('system'), null);
});

test('syncWindowTheme sends a theme once, and again only when it changes', async () => {
  calls.length = 0;
  syncWindowTheme('dark');
  syncWindowTheme('dark');
  syncWindowTheme('system');
  await Promise.resolve();
  assert.deepEqual(calls, [
    ['plugin:window|set_theme', { value: 'dark' }],
    ['plugin:window|set_theme', { value: null }],
  ]);
});

test('a refused call is retried on the next sync', async () => {
  calls.length = 0;
  fail = true;
  syncWindowTheme('light');
  await new Promise((resolve) => setTimeout(resolve, 0));
  fail = false;
  syncWindowTheme('light');
  assert.equal(calls.length, 2);
});
