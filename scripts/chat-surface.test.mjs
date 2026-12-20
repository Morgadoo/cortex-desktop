/** The question must occupy a row of its own even with WebKit compositing disabled. */
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const source = (path) => readFileSync(new URL(`../webview/${path}`, import.meta.url), 'utf8');

test('pinned question is a single fading line outside the scrolling reply', () => {
  const view = source('pages/app/chat/chat-view.ts');
  assert.match(view, /this\.el\.append\(this\.header, this\.planPanel, this\.sticky, this\.scroller, this\.bottom,/);
  const css = source('styles/app/chat/question-pinned-while.css');
  assert.match(css, /\.chat > \.sticky-prompt \{[^}]*flex: none/);
  assert.match(css, /white-space: nowrap; overflow: hidden; mask-image: linear-gradient/);
  assert.doesNotMatch(css, /position:\s*(absolute|sticky|fixed)/);
});
