import assert from 'node:assert/strict';
import test from 'node:test';
import type { ChatEvent, Part } from './api';
import { applyEvent, approvalNow, eventTopic, isWorking, modeOf, replyPending, setMode, state, workerStatus } from './state';

/** An event without its conversation, per variant (`Omit` over the whole union would merge them). */
type Bare = ChatEvent extends infer E ? (E extends ChatEvent ? Omit<E, 'conversationId'> : never) : never;

const id = 'chat-1';
const send = (...events: Bare[]) => events.map((e) => applyEvent({ ...e, conversationId: id } as ChatEvent));
const live = () => {
  const turn = state.live.get(id);
  assert.ok(turn, 'a live turn exists');
  return turn;
};
const part = (i: number): Part => {
  const p = live().parts[i];
  assert.ok(p, `part ${i} exists`);
  return p;
};

test('a turn knows where its own messages begin once its request is saved', () => {
  send({ type: 'started' });
  assert.equal(live().from, undefined);
  send({ type: 'submitted', from: 3 }, { type: 'text', text: 'Hi' }, { type: 'error', message: 'gone', failed: [] });
  assert.equal(live().from, 3, 'also once it failed: its live view stays');
  send({ type: 'started' });
  assert.equal(live().from, undefined);
  state.live.delete(id);
});

test('a chat works until its turn ends or fails, though the turn stays live until the saved reply is drawn', () => {
  assert.equal(isWorking(id), false);
  send({ type: 'started' }, { type: 'text', text: 'Hi' });
  assert.equal(isWorking(id), true);
  send({ type: 'done', cancelled: true });
  assert.ok(state.live.has(id));
  assert.equal(isWorking(id), false, 'a stopped chat has no running mark');
  send({ type: 'started' }, { type: 'error', message: 'gone', failed: [] });
  assert.equal(isWorking(id), false);
  state.live.delete(id);
});

test('a turn starts fresh, and text and reasoning deltas join their part', () => {
  send({ type: 'started' }, { type: 'reasoning', text: 'thinking ' }, { type: 'reasoning', text: 'more' }, { type: 'text', text: 'Hel' }, { type: 'text', text: 'lo' });
  assert.equal(live().seenStart, true);
  assert.deepEqual(live().parts, [
    { kind: 'reasoning', text: 'thinking more' },
    { kind: 'text', text: 'Hello' },
  ]);
  assert.equal(live().ends[0] !== undefined, true, 'starting the text part ended the reasoning part');
});

test('waiting for the first shared words does not count towards the thought or create a part', (t) => {
  t.mock.timers.enable({ apis: ['Date'], now: 100_000 });
  send({ type: 'started' }, { type: 'text', text: '' }, { type: 'reasoning', text: '' }, { type: 'reasoning', text: ' \n' });
  assert.deepEqual(live().parts, []);
  assert.deepEqual(live().starts, []);
  t.mock.timers.tick(17_000);
  send({ type: 'reasoning', text: 'First' }, { type: 'reasoning', text: ' ' }, { type: 'reasoning', text: 'step' });
  assert.deepEqual(part(0), { kind: 'reasoning', text: 'First step' });
  assert.equal(live().starts[0]! - live().startedAt, 17_000);
  t.mock.timers.tick(2000);
  send({ type: 'text', text: 'Hello' });
  assert.equal(live().ends[0]! - live().starts[0]!, 2000);
  send({ type: 'started' }, { type: 'text', text: 'Direct reply' }, { type: 'done', cancelled: false });
  assert.deepEqual(live().parts, [{ kind: 'text', text: 'Direct reply' }]);
});

test('timing still follows the first reasoning delta after a routing notice', (t) => {
  t.mock.timers.enable({ apis: ['Date'], now: 100_000 });
  send({ type: 'started' }, { type: 'notice', text: 'Route selected' });
  t.mock.timers.tick(12_000);
  send({ type: 'reasoning', text: 'Shared step' });
  t.mock.timers.tick(3000);
  send({ type: 'done', cancelled: true });
  assert.equal(live().ends[1]! - live().starts[1]!, 3000);
});

test('a tool call is pending, starts, and ends on its result', () => {
  send({ type: 'started' }, { type: 'toolPending', name: 'web_search', lines: 1 });
  assert.equal(live().pending, 'web_search');
  send({ type: 'toolPending', name: 'web_search', lines: 40 });
  assert.equal(live().written, 40, 'how much of the call there is so far');
  send({ type: 'toolStart', callId: 'c1', name: 'web_search', arguments: { q: 'x' } });
  assert.equal(live().pending, null);
  send({ type: 'toolEnd', callId: 'c1', output: 'found', isError: false });
  const tool = part(0);
  assert.equal(tool.kind, 'tool');
  assert.equal(tool.output, 'found');
  assert.equal(live().ends[0] !== undefined, true);
});

test('parallel delegates stop on their own result or cancellation and late events cannot restart them', () => {
  const start = { type: 'toolStart', callId: 'workers', name: 'delegate', arguments: {} } as const;
  const progress = { type: 'subagent', callId: 'workers', index: 0, title: 'Search', status: 'running', activity: 'reading' } as const;
  send({ type: 'started' }, start, progress, { ...start, callId: 'second' });
  assert.equal(live().ends[0], undefined);
  send({ ...progress, status: 'done' }, progress);
  assert.equal(state.subagents.get('workers')?.[0]?.status, 'done');
  const result = { type: 'toolEnd', callId: 'workers', output: '{}', isError: false } as const;
  send(result);
  const end = live().ends[0];
  assert.ok(end);
  send({ type: 'done', cancelled: true }, result);
  assert.equal(live().ended, true);
  assert.equal(live().ends[0], end);
  assert.ok(live().ends[1]);
  assert.equal(workerStatus(false, undefined, 'running'), 'failed');
  assert.equal(workerStatus(false, 'done', 'running'), 'done');
  state.live.delete(id);
  send(result, progress);
  assert.equal(state.live.has(id), false);
});

test('a question is answered by the end of its call', () => {
  send({ type: 'started' }, { type: 'toolStart', callId: 'q1', name: 'ask', arguments: {} }, { type: 'question', callId: 'q1', question: 'Which?', options: ['a', 'b'] });
  assert.deepEqual(live().question, { callId: 'q1', question: 'Which?', options: ['a', 'b'] });
  send({ type: 'toolEnd', callId: 'q1', output: 'a', isError: false });
  assert.equal(live().question, null);
});

test('steering, compaction and notices are recorded on the live turn', () => {
  send({ type: 'started' }, { type: 'steered', text: 'shorter' }, { type: 'compacting' });
  assert.deepEqual(live().steers, ['shorter']);
  assert.equal(live().compacting, true);
  send({ type: 'compacted', upto: 3 }, { type: 'notice', text: 'Learned a skill' });
  assert.equal(live().compacting, false);
  assert.deepEqual(part(0), { kind: 'notice', text: 'Learned a skill' });
});

test('saving a restore point stands on the live turn until it is over', () => {
  send({ type: 'started' }, { type: 'savingPoint', saving: true });
  assert.ok(live().savingPoint);
  send({ type: 'savingPoint', saving: false });
  assert.equal(live().savingPoint, undefined);
});

test('a retry stands on the live turn until the service answers, or the turn ends', () => {
  const retrying = { type: 'retrying', reason: 'unreachable', attempt: 2, attempts: 3, until: 5000 } as const;
  send({ type: 'started' }, { type: 'toolPending', name: 'web_search', lines: 1 }, retrying);
  assert.deepEqual(live().retry, { reason: 'unreachable', attempt: 2, attempts: 3, until: 5000 });
  assert.equal(live().pending, null, 'the call the failed attempt was writing is not coming');
  send({ ...retrying, reason: 'busy', attempt: 3 });
  assert.equal(live().retry?.reason, 'busy');
  send({ type: 'retryEnded' });
  assert.equal(live().retry, null);
  for (const end of [
    { type: 'done', cancelled: true },
    { type: 'error', message: 'no' },
  ] as const) {
    send({ type: 'started' }, retrying, end);
    assert.equal(live().retry, null, end.type);
  }
  state.live.delete(id);
  send({ type: 'retryEnded' });
  assert.equal(state.live.has(id), false);
  // Today and Activity say it too, so more than the chat is redrawn.
  assert.equal(eventTopic({ ...retrying, conversationId: id }, false), 'all');
});

test('a notice after the turn finished asks for a reload instead', () => {
  state.live.delete(id);
  assert.deepEqual(send({ type: 'notice', text: 'late' }), [true]);
  assert.equal(state.live.has(id), false);
});

test('done and error end the turn and ask for a reload', () => {
  send({ type: 'started' }, { type: 'text', text: 'partial' });
  assert.deepEqual(send({ type: 'done', cancelled: false }), [true]);
  assert.equal(live().ends[0] !== undefined, true);
  send({ type: 'started' });
  assert.deepEqual(send({ type: 'error', message: 'rate limited' }), [true]);
  assert.equal(live().error, 'rate limited');
});

test('titles, usage and sub-agent progress update the shared state', () => {
  state.conversations = [{ id, title: 'New chat' } as (typeof state.conversations)[number]];
  send({ type: 'title', title: 'Trip to Porto' });
  assert.equal(state.conversations[0]?.title, 'Trip to Porto');
  const usage = { input: 10, output: 5 } as unknown as Extract<ChatEvent, { type: 'usage' }>['usage'];
  send({ type: 'usage', usage, contextWindow: 128_000 });
  assert.equal(state.usage.get(id)?.window, 128_000);
  send({ type: 'subagent', callId: 'd1', index: 1, title: 'Search', status: 'running', activity: 'reading' });
  assert.equal(state.subagents.get('d1')?.[1]?.status, 'running');
});

test('delivered guidance shows where it joined', () => {
  send({ type: 'started' });
  send({ type: 'steered', text: 'green' });
  send({ type: 'steered', text: 'green' });
  assert.deepEqual(live().steers, ['green', 'green']);
  state.live.delete(id);
});

test('a call that broke off while it was written leaves with its line count', () => {
  send({ type: 'started' }, { type: 'toolPending', name: 'run_code', lines: 1 }, { type: 'toolPending', name: 'run_code', lines: 120 });
  assert.equal(live().written, 120);
  send({ type: 'retrying', reason: 'unreachable', attempt: 1, attempts: 3, until: 5000, since: 1000 });
  assert.equal(live().pending, null, 'the wait for the service has the line to itself');
  send({ type: 'retryEnded' }, { type: 'toolPending', name: 'run_code', lines: 1 });
  assert.deepEqual([live().retry, live().written], [null, 1], 'written again from its first line');
});

test('streaming events mark only their chat', () => {
  const ev = (e: Bare) => ({ ...e, conversationId: id }) as ChatEvent;
  for (const e of [ev({ type: 'text', text: 'x' }), ev({ type: 'reasoning', text: 'x' }), ev({ type: 'steered', text: 'x' }), ev({ type: 'toolPending', name: 'web_search', lines: 1 })]) {
    assert.deepEqual(eventTopic(e, false), { live: id }, e.type);
  }
  // A turn starting or ending, a tool's result or a new title changes more than the live turn.
  for (const e of [ev({ type: 'started' }), ev({ type: 'done', cancelled: false }), ev({ type: 'toolEnd', callId: 'c', output: '', isError: false }), ev({ type: 'title', title: 't' })]) {
    assert.equal(eventTopic(e, false), 'all', e.type);
  }
  // Text that opens a live turn the page had not seen also shows the chat running in the sidebar.
  assert.equal(eventTopic(ev({ type: 'text', text: 'x' }), true), 'all');
});

test('a sent message counts as answering until its turn starts, and after', () => {
  state.live.delete(id);
  state.awaiting.add(id);
  assert.equal(replyPending(id), true, 'before the turn starts');
  send({ type: 'started' });
  assert.equal(state.awaiting.has(id), false);
  assert.equal(replyPending(id), true, 'while it runs');
  send({ type: 'done', cancelled: false });
  state.live.delete(id);
  assert.equal(replyPending(id), false, 'after it ends');
  // A send whose turn never starts (an error first) does not stay "answering".
  state.awaiting.add(id);
  send({ type: 'error', message: 'no' });
  assert.equal(state.awaiting.has(id), false);
  state.live.delete(id);
});

test('a new profile is in Automatic in Chat and in Code, and a saved choice stays', () => {
  const store = new Map<string, string>();
  const g = globalThis as { localStorage?: unknown };
  const before = { storage: g.localStorage, conversations: state.conversations };
  g.localStorage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) };
  try {
    state.conversations = [{ id: 'code', workdir: '/w/a' }, { id: 'plain' }] as typeof state.conversations;
    assert.deepEqual([approvalNow('plain'), approvalNow('code')], ['auto', 'auto']);
    // As a start reads them from this computer. One pillar's choice is not the other's.
    store.set('cortex.chatApproval', 'ask');
    assert.deepEqual([approvalNow('plain'), approvalNow('code')], ['ask', 'auto']);
    store.set('cortex.mode', 'plan');
    assert.deepEqual([approvalNow('plain'), approvalNow('code')], ['ask', 'plan']);
  } finally {
    g.localStorage = before.storage;
    state.conversations = before.conversations;
  }
});

test('each Code chat keeps its own mode; a new one starts with the last picked outside a chat', () => {
  const store = new Map<string, string>();
  const g = globalThis as { localStorage?: unknown };
  const before = { storage: g.localStorage, conversations: state.conversations, approval: state.approval };
  g.localStorage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) };
  try {
    state.conversations = [
      { id: 'a', workdir: '/w/a' },
      { id: 'b', workdir: '/w/b' },
    ] as typeof state.conversations;
    assert.equal(modeOf('a'), 'auto');
    assert.equal(approvalNow('plain'), 'auto');
    store.set('cortex.chatApproval', 'ask');
    assert.equal(approvalNow('plain'), 'ask');
    // Asking first in task A, as in the parallel demo, leaves task B in Automatic.
    setMode('ask', 'a');
    assert.equal(approvalNow('a'), 'ask');
    assert.equal(approvalNow('b'), 'auto');
    // Picked on the Code home, the mode is the one new chats start with; A keeps its own.
    setMode('accept_edits', null);
    assert.equal(modeOf('b'), 'accept_edits');
    assert.equal(modeOf('a'), 'ask');
    assert.equal(modeOf('new'), 'accept_edits');
  } finally {
    g.localStorage = before.storage;
    state.conversations = before.conversations;
    state.approval = before.approval;
  }
});

test('streamed usage keeps the previous total for the whole turn', () => {
  const usage = { inputTokens: 10, outputTokens: 20, cost: 1, estimatedCost: 0, brokenCost: 0, cachedTokens: 0, contextTokens: 0 };
  send({ type: 'usage', usage, contextWindow: 100 }, { type: 'started' }, { type: 'usage', usage: { ...usage, cost: 2 }, contextWindow: 100 });
  assert.equal(state.usageBeforeTurn.get(id)?.cost, 1);
});
