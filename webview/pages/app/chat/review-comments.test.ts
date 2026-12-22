import assert from 'node:assert/strict';
import test from 'node:test';
import type { Pref } from '../core/prefs';
import { overlapGroups, MAX_CODE_LINES, ReviewStore, commentFrom, commentLabel, numberLines, placeComments, reviewMessage, splitRows, unifiedRows, type ReviewComment } from './review-comments';

// One file's diff as `changes.ts` cuts it: two hunks, a replaced line, a removal, a note.
const DIFF = ['@@ -1,4 +1,5 @@', ' import os', '-x = 1', '+x = 2', '+y = 3', ' ', '@@ -10,3 +11,2 @@', ' def f():', '-    return 1', '\\ No newline at end of file', ''];

/** A preference kept in memory, standing in for local storage. */
function memoryPref<T>(initial: T): Pref<T> & { value: T } {
  const p = {
    value: initial,
    get: () => JSON.parse(JSON.stringify(p.value)) as T,
    set: (v: T) => {
      p.value = JSON.parse(JSON.stringify(v)) as T;
      return true;
    },
  };
  return p;
}

const base = (text: string, path = 'app.py', mode: ReviewComment['mode'] = 'uncommitted') => ({ id: text, mode, path, text });

test('lines take their old and new numbers from each hunk header', () => {
  const lines = numberLines(DIFF);
  const nums = lines.map((l) => [l.kind, l.old, l.new]);
  assert.deepEqual(nums, [
    ['hunk', null, null],
    ['ctx', 1, 1],
    ['del', 2, null],
    ['add', null, 2],
    ['add', null, 3],
    ['ctx', 3, 4],
    ['hunk', null, null],
    ['ctx', 10, 11],
    ['del', 11, null],
    ['note', null, null],
    ['note', null, null],
  ]);
  assert.equal(lines[3]!.text, 'x = 2');
});

test('Unified has a row per line; Split pairs a removal with the addition that replaces it', () => {
  const lines = numberLines(DIFF);
  const unified = unifiedRows(lines);
  assert.equal(unified.length, 10, 'the empty trailing line is dropped');
  assert.deepEqual(unified[2]!.ref, { side: 'old', n: 2 });
  assert.equal(unified[0]!.ref, null);

  const split = splitRows(lines);
  const shape = split.map((r) => r.cells.map((c) => (c ? `${c.kind}:${c.old ?? c.new}` : '-')).join(' | '));
  assert.deepEqual(shape, ['hunk:null | hunk:null', 'ctx:1 | ctx:1', 'del:2 | add:2', '- | add:3', 'ctx:3 | ctx:3', 'hunk:null | hunk:null', 'ctx:10 | ctx:10', 'del:11 | -', 'note:null | note:null']);
  assert.deepEqual(split[2]!.ref, { side: 'new', n: 2 }, 'a paired row is picked by its new line');
  assert.deepEqual(split[7]!.ref, { side: 'old', n: 11 });
});

test('one line, a range, a removed line and a mixed range give their lines, label and code', () => {
  const rows = unifiedRows(numberLines(DIFF));
  const one = commentFrom(rows, 3, 3, base('a'))!;
  assert.deepEqual(one.at, { side: 'new', n: 2 });
  assert.deepEqual(one.lines, { new: [2, 2], old: null });
  assert.deepEqual(one.code, ['+x = 2']);
  assert.equal(commentLabel(one), 'Line 2');

  const range = commentFrom(rows, 5, 1, base('b'))!;
  assert.deepEqual(range.at, { side: 'new', n: 4 }, 'the comment goes under the last line, whichever end was picked first');
  assert.deepEqual(range.lines, { new: [1, 4], old: [2, 2] });
  assert.deepEqual(range.code, [' import os', '-x = 1', '+x = 2', '+y = 3', ' ']);
  assert.equal(commentLabel(range), 'Lines 1–4');

  const removed = commentFrom(rows, 8, 8, base('c'))!;
  assert.deepEqual(removed.lines, { new: null, old: [11, 11] });
  assert.equal(commentLabel(removed), 'Removed line 11');

  assert.equal(commentFrom(rows, 0, 0, base('d')), null, 'a hunk header alone cannot be commented');
  const fromHeader = commentFrom(rows, 6, 7, base('e'))!;
  assert.deepEqual(fromHeader.code, [' def f():'], 'hunk headers are left out of the code');
});

test('a Split range keeps the lines in diff order and counts each once', () => {
  const rows = splitRows(numberLines(DIFF));
  const c = commentFrom(rows, 1, 3, base('a'))!;
  assert.deepEqual(c.code, [' import os', '-x = 1', '+x = 2', '+y = 3']);
  assert.deepEqual(c.at, { side: 'new', n: 3 });
});

test('comments survive re-rendering: placed again from the store, in either view, in their mode only', () => {
  const pref = memoryPref<Record<string, ReviewComment[]>>({});
  const lines = numberLines(DIFF);
  const first = new ReviewStore(pref);
  first.add('chat-1', commentFrom(unifiedRows(lines), 2, 2, base('on the removed line'))!);
  first.add('chat-1', commentFrom(unifiedRows(lines), 4, 4, base('on y'))!);
  first.add('chat-1', commentFrom(unifiedRows(lines), 4, 4, base('in branch mode', 'app.py', 'branch'))!);

  // The panel closed and opened again: a new store reads what the first saved.
  const again = new ReviewStore(pref).list('chat-1').filter((c) => c.mode === 'uncommitted');
  const unified = placeComments(unifiedRows(lines), again);
  assert.deepEqual(
    [...unified.under.entries()].map(([i, cs]) => [i, cs.map((c) => c.text)]),
    [
      [2, ['on the removed line']],
      [4, ['on y']],
    ]
  );
  const split = placeComments(splitRows(lines), again);
  assert.deepEqual(
    [...split.under.entries()].map(([i, cs]) => [i, cs.map((c) => c.text)]),
    [
      [2, ['on the removed line']],
      [3, ['on y']],
    ]
  );
  assert.deepEqual(unified.orphans, []);

  // The diff changed under a comment: it is still listed, as an orphan.
  const moved = placeComments(unifiedRows(numberLines(['@@ -1,1 +1,1 @@', '-a', '+b'])), again);
  assert.equal(moved.under.size, 0);
  assert.deepEqual(
    moved.orphans.map((c) => c.text),
    ['on the removed line', 'on y']
  );
});

test('the store edits, removes and clears one conversation without touching another', () => {
  const pref = memoryPref<Record<string, ReviewComment[]>>({});
  const store = new ReviewStore(pref);
  const rows = unifiedRows(numberLines(DIFF));
  store.add('a', commentFrom(rows, 3, 3, base('one'))!);
  store.add('a', commentFrom(rows, 4, 4, base('two'))!);
  store.add('b', commentFrom(rows, 4, 4, base('other chat'))!);
  store.update('a', 'one', 'one, edited');
  store.remove('a', 'two');
  assert.deepEqual(
    new ReviewStore(pref).list('a').map((c) => c.text),
    ['one, edited']
  );
  store.clear('a');
  assert.deepEqual(new ReviewStore(pref).list('a'), []);
  assert.ok(!('a' in pref.value), 'an emptied conversation leaves nothing behind');
  assert.deepEqual(
    new ReviewStore(pref).list('b').map((c) => c.text),
    ['other chat']
  );
});

test('the store keeps the 50 most recently touched conversations', () => {
  const pref = memoryPref<Record<string, ReviewComment[]>>({});
  const store = new ReviewStore(pref);
  const c = commentFrom(unifiedRows(numberLines(DIFF)), 3, 3, base('x'))!;
  for (let i = 0; i < 55; i++) store.add(`chat-${i}`, c);
  store.add('chat-0', { ...c, id: 'y' });
  const kept = Object.keys(pref.value);
  assert.equal(kept.length, 50);
  assert.ok(kept.includes('chat-0'), 'touched again, so kept');
  assert.ok(!kept.includes('chat-1') && !kept.includes('chat-5') && kept.includes('chat-6'));
});

test('a store whose storage refuses writes still keeps the comments for the session', () => {
  const store = new ReviewStore({ get: () => ({}), set: () => false });
  store.add('a', commentFrom(unifiedRows(numberLines(DIFF)), 3, 3, base('kept'))!);
  assert.equal(store.list('a').length, 1);
});

test('the message quotes each comment with its file, lines, code and text, in file and line order', () => {
  const rows = unifiedRows(numberLines(DIFF));
  const util = unifiedRows(numberLines(['@@ -3,2 +3,2 @@', '-a = 1', '-b = 2', '+a = 10', '+b = 20']));
  const message = reviewMessage([commentFrom(rows, 8, 8, base('Why was this removed?'))!, commentFrom(util, 3, 4, base('  Use constants.  ', 'src/util.py'))!, commentFrom(rows, 3, 3, base('Should be 3.'))!]);
  assert.equal(
    message,
    [
      'Review comments on the changes. Address each one in the code; where a comment asks a question, answer it.',
      '',
      '1. `app.py`, line 2',
      '```diff',
      '+x = 2',
      '```',
      'Should be 3.',
      '',
      '2. `app.py`, removed line 11 (old file)',
      '```diff',
      '-    return 1',
      '```',
      'Why was this removed?',
      '',
      '3. `src/util.py`, lines 3–4',
      '```diff',
      '+a = 10',
      '+b = 20',
      '```',
      'Use constants.',
    ].join('\n')
  );
});

test('code holding backticks gets a longer fence, and long ranges are cut', () => {
  const rows = unifiedRows(numberLines(['@@ -0,0 +1,2 @@', '+```js', '+let a = `x`;']));
  const message = reviewMessage([commentFrom(rows, 1, 2, base('Fence'))!]);
  assert.ok(message.includes('\n````diff\n+```js\n+let a = `x`;\n````\n'), message);

  const many = ['@@ -0,0 +1,60 @@', ...Array.from({ length: 60 }, (_, i) => `+line ${i + 1}`)];
  const long = reviewMessage([commentFrom(unifiedRows(numberLines(many)), 1, 60, base('Too long'))!]);
  assert.ok(long.includes(`+line ${MAX_CODE_LINES}\n… 20 more lines\n\`\`\``));
  assert.ok(!long.includes(`+line ${MAX_CODE_LINES + 1}\n`));
  assert.ok(long.includes('`app.py`, lines 1–60'));
});

test('overlap messages mention shared files once and keep distinct files', () => {
  assert.deepEqual(
    overlapGroups([
      { title: 'A', files: ['x', 'y'] },
      { title: 'B', files: ['x'] },
    ]),
    [
      { title: 'A, B', files: ['x'] },
      { title: 'A', files: ['y'] },
    ]
  );
});
