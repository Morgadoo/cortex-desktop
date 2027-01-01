import assert from 'node:assert/strict';
import test from 'node:test';
import { does, held, opening, outcome, outcomes, stepsOf } from './trial-steps';

const line = (step: Record<string, unknown>) => {
  const { text, slots } = does(step);
  return text.replace(/\{(\d)\}/g, (_, n) => slots[Number(n)]!);
};

test('each kind of step is said in plain words, and code is never shown as something seen', () => {
  assert.equal(line({ click: 'Start' }), 'Click “Start”');
  assert.equal(line({ key: 'KeyW', seconds: 2 }), 'Hold W for 2 s');
  assert.equal(line({ key: 'w', seconds: 60 }), 'Hold W for 8 s', 'no key is held longer');
  assert.equal(line({ key: 'ArrowLeft' }), 'Press ←');
  assert.equal(line({ press: 'Space' }), 'Press Space');
  assert.equal(line({ press: 'left' }), 'Press the left mouse button');
  assert.equal(line({ press: 'right', seconds: 1.5 }), 'Hold the right mouse button for 1.5 s');
  assert.equal(line({ type: 'Ana', into: 'Name' }), 'Write “Ana” in “Name”');
  assert.equal(line({ wait: 1 }), 'Wait 1 s');
  assert.equal(line({ move: [10, 0] }), 'Move the mouse');
  assert.equal(line({ run: 'return score' }), 'Read or change a value in the app');
  assert.equal(line({ jump: 1 }), 'Do something in the app');
  assert.ok(line({ click: 'x'.repeat(500) }).length < 80);
});

test('only a key is written on the picture', () => {
  assert.deepEqual(held({ key: 'shiftleft', seconds: 2 }), { key: 'Shift', seconds: '2' });
  assert.deepEqual(held({ press: 'e' }), { key: 'E', seconds: '' });
  assert.deepEqual(held({ keys: ['w', 'Space'], seconds: 1 }), { key: 'W + Space', seconds: '1' });
  assert.equal(line({ keys: ['w', 'Space'], seconds: 1 }), 'Hold W + Space for 1 s');
  assert.equal(held({ press: 'left', seconds: 2 }), null);
});

test('steps are read as the engine reads them', () => {
  assert.equal(stepsOf([{ wait: 1 }, { key: 'w' }]).length, 2);
  assert.equal(stepsOf('[{"click":"Go"}]').length, 1);
  assert.equal(stepsOf({ click: 'Go' }).length, 1);
  assert.deepEqual(
    stepsOf([
      { press: 'left', wait: 1 },
      { wait: 2, click: null },
    ]),
    [{ press: 'left' }, { wait: 1 }, { click: null, wait: 2 }]
  );
  for (const none of [[], {}, '', 'click Go', true, undefined, ['a']]) assert.deepEqual(stepsOf(none), []);
});

// The very words of `report()` (`the_report_says_what_the_person_would_find` in trial.rs).
const REPORT = [
  'The app was opened out of sight, in the same frame the user has: no network, 1280 x 800.',
  'No errors.',
  'Step 1: {"click":"Start"}: failed: nothing on the page is called "Start"',
  'Step 2: {"run":"return 1"}: gave 1',
  'Step 3: {"key":"Space"}: done, and nothing in the picture changed',
  'Step 4: {"key":"w"}: done, and the picture hardly changed (0.04 %)',
  'Step 5: {"key":"a"}: done; 30 % of the picture changed',
  'Step 6: {"key":"h"}: done, and this came onto the page: "Holding \\"1\\" of 5"; the app gave the file "list.csv" (1200 bytes), which the user saves where they choose; it begins "Date;Amount"',
  'Step 7: {"click":"Print"}: done; the user is asked to print, in a dialog that does not open here',
  'Step 8: {"wait":1}: no answer',
  'On the page now: {"text":"Step 1: {}","title":"T"}',
].join('\n');
const STEPS = [{ click: 'Start' }, { run: 'return 1' }, { key: 'Space' }, { key: 'w' }, { key: 'a' }, { key: 'h' }, { click: 'Print' }, { wait: 1 }];

test('a saved result says how each step went', () => {
  const went = outcomes(STEPS, REPORT);
  assert.deepEqual(
    went.map((how) => how?.ok),
    [false, true, true, true, true, true, true, false]
  );
  const says = went.map((how) => how!.says.map((said) => said.text));
  assert.deepEqual(says[0], ['Nothing on the page is called “{0}”']);
  assert.deepEqual(went[0]!.says[0]!.slots, ['Start']);
  assert.deepEqual(says[2], ['Done, and nothing in the picture changed']);
  assert.deepEqual(says[4], ['Done, and the picture changed']);
  assert.deepEqual(says[5], ['Done, and this came onto the page: “{0}”', 'The app gave the file “{0}”']);
  assert.deepEqual(went[5]!.says[0]!.slots, ['Holding "1" of 5']);
  assert.deepEqual(says[6], ['Done', 'The app asked to print']);
});

test('a step is not said to have gone well or badly when its line cannot be trusted', () => {
  assert.deepEqual(outcomes(STEPS.slice(0, 2), null), [null, null]);
  assert.deepEqual(outcomes([{ click: 'Other' }], REPORT), [null], 'another step');
  // An error of the page that spreads over lines, and looks like a line of the report.
  const forged = 'Step 1: {"run":"x"}: failed: a\nStep 2: {"wait":1}: failed: b\nStep 2: {"wait":1}: done';
  assert.deepEqual(
    outcomes([{ run: 'x' }, { wait: 1 }], forged).map((how) => how?.ok),
    [false, undefined]
  );
  assert.equal(outcome('something new'), null);
  const long = { type: 'é'.repeat(200) };
  assert.equal(outcomes([long], `Step 1: ${JSON.stringify(long).slice(0, 120)}: done`)[0]?.ok, true, 'cut as the report cuts it');
  const written = outcomes(stepsOf('[{"type":"a}: b","into":"c"},{"wait":1.0}]'), 'Step 1: {"into":"c","type":"a}: b"}: done\nStep 2: {"wait":1.0}: no answer');
  assert.deepEqual(
    written.map((how) => how?.ok),
    [true, false],
    'written by the model as text, in its own order'
  );
  assert.equal(outcomes(Array(33).fill({ wait: 1 }), '').length, 30, 'one trial makes thirty');
});

test('a trial without steps says how the app opened', () => {
  const [first] = REPORT.split('\n');
  assert.equal(opening(`${first}\nNo errors.`)?.ok, true);
  assert.equal(opening(`${first}\nError: x is not defined (line 3)`)?.says[0]?.text, 'It opened with errors');
  assert.equal(opening('Apps cannot be tried on this computer.'), null);
});

test("a step that a person could not make says so in the app's words", () => {
  const says = (why: string) => outcome(`failed: ${why}`)?.says[0]?.text;
  assert.match(says('the click was lost, as it is for the user: the app replaced "Sell" while the mouse was down on it') ?? '', /^The click was lost/);
  assert.match(says('the click was lost, as it is for the user: the app writes the text of "Save" again while it is pressed') ?? '', /drew the button again/);
  assert.match(says('the field lost the focus after "A": the app drew it again') ?? '', /^The field stopped/);
  assert.match(says('<p> is drawn over "Sell", so the user cannot click it') ?? '', /^Something is drawn over/);
});
