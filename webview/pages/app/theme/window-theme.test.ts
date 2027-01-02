import assert from 'node:assert/strict';
import test from 'node:test';
import { isDark } from './stored-theme';
import { syncWindowTheme, windowTheme } from './window-theme';

const calls: [string, unknown][] = [];
let fail = false;
let userAgent = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15';
Object.defineProperty(globalThis, 'navigator', { configurable: true, get: () => ({ userAgent }) });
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

test('System restores the isolated desktop preference even when WebKit follows the last override', () => {
  const page = window as Window & { cortexSystemDark?: boolean };
  let mediaDark = false;
  Object.assign(page, { matchMedia: () => ({ matches: mediaDark }) });
  try {
    for (const dark of [true, false]) {
      page.cortexSystemDark = dark;
      mediaDark = !dark;
      const opposite = dark ? 'light' : 'dark';
      assert.equal(isDark('system'), dark);
      assert.equal(isDark(opposite), !dark);
      assert.equal(windowTheme(opposite), opposite);
      assert.equal(windowTheme('system'), dark ? 'dark' : 'light');
    }
  } finally {
    delete page.cortexSystemDark;
  }
  assert.equal(isDark('system'), true);
  mediaDark = false;
  assert.equal(isDark('system'), false);
});

test('syncWindowTheme sends each theme, and a refusal stays quiet', async () => {
  calls.length = 0;
  syncWindowTheme('dark');
  syncWindowTheme('dark');
  fail = true;
  syncWindowTheme('system');
  await new Promise((resolve) => setTimeout(resolve, 0));
  fail = false;
  assert.deepEqual(calls, [
    ['plugin:window|set_theme', { value: 'dark' }],
    ['plugin:window|set_theme', { value: 'dark' }],
    ['plugin:window|set_theme', { value: null }],
  ]);
});

test('syncWindowTheme leaves the window alone off Linux', () => {
  calls.length = 0;
  for (userAgent of ['Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/120', 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)']) {
    syncWindowTheme('dark');
  }
  userAgent = 'Mozilla/5.0 (X11; Linux x86_64)';
  assert.deepEqual(calls, []);
});
