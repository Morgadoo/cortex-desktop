/** A saved limit stop keeps the queue under manual control and suppresses paid suggestions. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { clearDraft, drafts, recoverDraft, saveDraft, saveDraftSoon, setTemporaryNext, temporaryChats } from './drafts';
import { addSteer, dropSteer, earlierChats, finishQueue, loadQueues, pausedQueues, queued, setQueue, settleEarlier, settleQueue, STEERED, steerDelivered, steersWaiting } from './queue';

const store = new Map<string, string>();
(globalThis as { localStorage?: unknown }).localStorage = {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
};
/** Ends one turn of `id` as the window does, and says what was sent without the person asking. */
function endTurn(id: string, how: 'answered' | 'failed' | 'stopped' | 'limit'): string[] {
  const sent: string[] = [];
  const clean = how === 'answered' || how === 'limit';
  settleQueue(id, clean);
  finishQueue(id, clean, how === 'limit' ? { limitStop: { limit: 'cost', at: 1 } } : {}, { renderChips: () => {}, send: (text) => sent.push(text), suggest: () => {} });
  return sent;
}

for (const limit of ['cost', 'monthly', 'time', 'steps', undefined] as const) {
  test(`automatic actions after ${limit ?? 'normal'} completion`, () => {
    const id = limit ?? 'normal';
    const calls: string[] = [];
    const saved = limit ? { limitStop: { limit, at: 1 } } : {};
    const finish = () =>
      finishQueue(id, true, saved, {
        renderChips: () => calls.push('render'),
        send: (text, chat) => calls.push(`send ${text} to ${chat}`),
        suggest: (chat) => calls.push(`suggest for ${chat}`),
      });
    finish();
    assert.deepEqual(calls, limit ? [] : ['suggest for normal']);
    calls.length = 0;
    setQueue(id, ['first', 'second']);
    finish();
    assert.deepEqual(calls, limit ? ['render'] : ['render', 'send first to normal']);
    assert.deepEqual(queued.get(id), limit ? ['first', 'second'] : ['second']);
    setQueue(id, []);
  });
}

test('a failed reload cannot start a paid turn', () => {
  const actions = { renderChips: () => {}, send: () => assert.fail('sent'), suggest: () => assert.fail('suggested') };
  finishQueue('unknown', true, undefined, actions);
  setQueue('unknown', ['wait']);
  finishQueue('unknown', true, undefined, actions);
  assert.deepEqual(queued.get('unknown'), ['wait']);
  setQueue('unknown', []);
});

for (const how of ['failed', 'stopped', 'limit'] as const) {
  test(`nothing goes by itself after a turn that ${how === 'limit' ? 'reached a limit' : how}, nor after the next one`, () => {
    addSteer(how, 'shorter, please');
    setQueue(how, ['then the list']);
    assert.deepEqual(endTurn(how, how), []);
    assert.deepEqual(queued.get(how), ['shorter, please', 'then the list'], 'guidance first, in the order it was written');
    assert.deepEqual(steersWaiting(how), []);
    // The person presses Continue, and that turn answers: what waited still waits for them.
    assert.deepEqual(endTurn(how, 'answered'), []);
    assert.equal(queued.get(how)?.length, 2);
    setQueue(how, []);
  });
}

test('guidance that came too late for a finished answer goes next', () => {
  addSteer('late', 'and in blue');
  assert.deepEqual(endTurn('late', 'answered'), ['and in blue']);
  assert.equal(queued.has('late'), false);
});

test('identical guidance is delivered one at a time, and a refused one is handed back once', () => {
  const first = addSteer('twice', 'green');
  addSteer('twice', 'green');
  steerDelivered('twice', 'green');
  assert.deepEqual(steersWaiting('twice'), ['green']);
  assert.equal(dropSteer('twice', first), false, 'the first one was delivered');
  steerDelivered('twice', 'green');
  assert.deepEqual(steersWaiting('twice'), []);
});

test('what waited when Cortex closed is there again, except what the task had received', () => {
  const at = addSteer('closed', 'take the maps').at;
  addSteer('closed', 'take the maps');
  addSteer('closed', 'and water');
  setQueue('closed', ['check the tyres']);
  loadQueues();
  assert.deepEqual(earlierChats(), ['closed']);
  const turn = (text: string, time: number) => ({ role: 'user', time: new Date(time).toISOString(), parts: [{ kind: 'text', text }] });
  const turns = [turn(`${STEERED}and water`, at - 60_000), turn(`${STEERED}take the maps`, at + 5)];
  // Still running, as when only the window closed: the rest may yet be delivered.
  settleEarlier({ id: 'closed', running: true, turns });
  assert.deepEqual(steersWaiting('closed'), ['take the maps', 'and water']);
  assert.equal(pausedQueues.has('closed'), false);
  // Even a turn that answers leaves them for the saved chat to settle.
  assert.equal(settleQueue('closed', true), true);
  settleEarlier({ id: 'closed', running: false, turns });
  assert.deepEqual(queued.get('closed'), ['take the maps', 'and water', 'check the tyres']);
  assert.deepEqual(endTurn('closed', 'answered'), [], 'it waits for the person');
  setQueue('closed', []);
});

test('a window saves only the chats it changed', () => {
  setQueue('mine', ['one']);
  const saved = JSON.parse(store.get('cortex.queue')!);
  store.set('cortex.queue', JSON.stringify({ ...saved, queues: { ...saved.queues, theirs: ['two'] } }));
  setQueue('mine', []);
  assert.deepEqual(JSON.parse(store.get('cortex.queue')!).queues, { theirs: ['two'] });
  store.clear();
});

test('a temporary chat leaves nothing on disk', () => {
  temporaryChats.add('temp');
  addSteer('temp', 'secret guidance');
  setQueue('temp', ['secret message']);
  saveDraft('temp', 'secret draft');
  assert.equal([...store.values()].join().includes('secret'), false);
  assert.deepEqual(endTurn('temp', 'failed'), []);
  assert.deepEqual(queued.get('temp'), ['secret guidance', 'secret message']);
  assert.equal(drafts().temp, 'secret draft');
  assert.equal([...store.values()].join().includes('secret'), false);
  saveDraft('temp', '');
  setQueue('temp', []);
  temporaryChats.delete('temp');
});

test('the first message of a temporary chat stays in memory, before it is sent and when it cannot be', () => {
  const disk = () => [...store.values()].join();
  saveDraft('home', 'secret start');
  assert.ok(disk().includes('secret'), 'a new chat is kept until it is made temporary');
  setTemporaryNext(true);
  saveDraft('home', 'secret start');
  saveDraft('project:p', 'secret for the project');
  assert.equal(disk().includes('secret'), false);
  assert.equal(drafts().home, 'secret start');
  saveDraft('home', '');
  // Refused after the window moved to the chat, where more was typed.
  temporaryChats.add('refused');
  saveDraft('refused', 'secret rest');
  recoverDraft('home', 'secret start', [], { draftKey: 'project:p', textarea: { value: '' }, attachments: [] }, 'refused');
  assert.equal(drafts().home, 'secret start\nsecret rest');
  assert.equal(disk().includes('secret'), false);
  saveDraft('project:p', '');
  setTemporaryNext(false);
  saveDraft('home', 'kept again');
  assert.equal(drafts().home, 'kept again');
  assert.ok(disk().includes('kept again'));
  store.clear();
});

test('what is typed is saved while the person still types, under the chat then in the box', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'], now: 0 });
  const box = { draftKey: 'typing', textarea: { value: 'one' } };
  saveDraftSoon(box);
  t.mock.timers.tick(300);
  box.textarea.value = 'one two';
  saveDraftSoon(box);
  assert.equal(drafts().typing, undefined);
  t.mock.timers.tick(100);
  assert.equal(drafts().typing, 'one two', 'typing on does not put it off');
  saveDraftSoon(box);
  Object.assign(box, { draftKey: 'other', textarea: { value: 'elsewhere' } });
  t.mock.timers.tick(400);
  assert.deepEqual(drafts(), { typing: 'one two', other: 'elsewhere' });
  store.clear();
});

test('a new chat starts empty and leaves what is typed in the chat before it', () => {
  const box = { draftKey: 'before', text: 'half a sentence', setText: (text: string) => void (box.text = text) };
  saveDraft('home', 'an old start');
  clearDraft('home', box);
  assert.equal(box.text, 'half a sentence', 'the box still belongs to the chat being left');
  assert.equal(drafts().home, undefined);
  box.draftKey = 'home';
  clearDraft('home', box);
  assert.equal(box.text, '');
});
