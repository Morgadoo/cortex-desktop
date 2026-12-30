import assert from 'node:assert/strict';
import test from 'node:test';
import { byClass, byTag, installFakeDom } from '../../../testing/fake-dom';
import type { Part } from '../core/api';
import type { TrialShown } from '../core/generated/ipc';

installFakeDom();
Object.assign(document, { getElementById: () => ({ textContent: '' }) });
const { renderTrial, TrialView } = await import('./trial-view');

const STEPS = [{ click: '<b>Go</b>' }, { key: 'w', seconds: 2 }, { run: 'return secret' }];
const event = (over: Partial<TrialShown>): TrialShown => ({ conversationId: 'c', callId: 'a', at: 1, of: 3, step: null, lands: null, to: null, away: false, before: null, picture: null, pictured: 0, ...over });

test('the live view patches its own picture, pointer, keys and line', () => {
  const view = new TrialView('c', 'a', STEPS);
  const [image] = byTag(view.el, 'img');
  const [pointer] = byClass(view.el, 'trial-pointer');
  const [keys] = byClass(view.el, 'trial-keys');
  const now = () => byClass(view.el, 'trial-now')[0]!.textContent;
  assert.equal(now(), 'Opening the app');
  assert.ok(view.shows(event({})) && !view.shows(event({ callId: 'b' })) && !view.shows(event({ conversationId: 'd' })));
  view.apply(event({ at: 5, step: 0, lands: [0.25, 0.5], picture: 'AQID', pictured: 4 }));
  assert.equal((image as unknown as HTMLImageElement).src, 'data:image/jpeg;base64,AQID');
  assert.equal(now(), 'Step 1 of 3: Click “<b>Go</b>”');
  assert.equal(byTag(view.el, 'b').length, 0, 'a name is text');
  const hidden = (el: unknown) => (el as HTMLElement).hidden;
  assert.ok(!hidden(pointer) && hidden(keys));
  assert.equal(pointer!.style.props.get('left'), '25%');
  assert.equal(byClass(pointer, 'trial-mark').length, 1);
  view.apply(event({ at: 4, step: 2 }));
  assert.match(now(), /^Step 1 of 3/, 'what comes late changes nothing');
  view.apply(event({ at: 6, step: 1, before: [0, 'done; 30 % of the picture changed'] }));
  assert.ok(!hidden(pointer) && !hidden(keys), 'the pointer rests while a key is held');
  assert.equal(keys!.textContent, 'W2 s');
  assert.match(byClass(view.el, 'trial-before')[0]!.textContent, /^Step 1: Click “<b>Go<\/b>”.*the picture changed$/);
  view.apply(event({ at: 7, step: 2, before: [1, 'done'] }));
  assert.ok(hidden(pointer) && hidden(keys));
  assert.equal(now(), 'Step 3 of 3: Read or change a value in the app');
  assert.equal(byTag(view.el, 'img')[0], image, 'the same picture element');
});

test('a click outside the visible part is said, with no pointer', () => {
  const view = new TrialView('c', 'a', STEPS);
  view.apply(event({ at: 2, step: 0, away: true }));
  assert.match(byClass(view.el, 'trial-now')[0]!.textContent, /outside the part of the app/);
  assert.equal((byClass(view.el, 'trial-pointer')[0] as unknown as HTMLElement).hidden, true);
  view.apply(event({ at: 3, step: 1, before: [0, 'done'] }));
  assert.match(byClass(view.el, 'trial-before')[0]!.textContent, /outside the part of the app/, 'a click is over too soon to read it');
});

test('a chat saved before lists what was tried, without its code', () => {
  const part = (output: string | null): Extract<Part, { kind: 'tool' }> => ({ kind: 'tool', callId: 'a', name: 'canvas', arguments: { id: 'x', try: STEPS }, output, isError: false });
  const list = renderTrial(part('Step 1: {"click":"<b>Go</b>"}: failed: nothing on the page is called "<b>Go</b>"\nStep 2: {"key":"w","seconds":2}: done'), false, 'c')!;
  const rows = byTag(list, 'li').map((li) => li.textContent);
  assert.equal(rows.length, 3);
  assert.match(rows[0]!, /Click “<b>Go<\/b>”Failed.*Nothing on the page is called/);
  assert.equal(rows[1], 'Hold W for 2 sDone');
  assert.equal(rows[2], 'Read or change a value in the app', 'how it went is not guessed');
  assert.equal(renderTrial({ ...part('Only an app can be tried.'), isError: true }, false, 'c'), null, 'nothing was done');
});
