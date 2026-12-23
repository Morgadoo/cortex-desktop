import assert from 'node:assert/strict';
import test from 'node:test';
import { readFailure } from './failure';

test("a program's words are told apart from the app's own sentence", () => {
  assert.deepEqual(readFailure('Choose a project folder first.'), { advice: 'Choose a project folder first.', program: '', words: '' });
  assert.deepEqual(readFailure(new Error('[said:git]\nfatal: not a git repository')), { advice: '', program: 'git', words: 'fatal: not a git repository' });
  assert.deepEqual(readFailure('Add the filter yourself.\n[said:/usr/bin/gh]\nHTTP 502\nsecond line'), { advice: 'Add the filter yourself.', program: '/usr/bin/gh', words: 'HTTP 502\nsecond line' });
});
