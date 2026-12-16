import assert from 'node:assert/strict';
import test from 'node:test';
import type { Part } from '../core/api';
import { CHAT_CITE, citedChats, openCitation, resolveChat, turnFor, type OpenDeps } from './chat-citations';

const VIAGEM = 'aaaaaaaa-1111-4111-8111-111111111111';
const ORCAMENTO = 'bbbbbbbb-2222-4222-8222-222222222222';

/** A turn's search_project call, as the transcript carries it. */
const searched = (results: unknown[]): Part => ({ kind: 'tool', name: 'search_project', callId: 'c1', arguments: { query: 'Alfama' }, output: JSON.stringify({ query: 'Alfama', results }), isError: false }) as unknown as Part;

const parts = [
  searched([
    { cite: '[chat:aaaaaaaa#4]', kind: 'message', chat: VIAGEM, title: 'Viagem', message: 4, text: 'We stay in Alfama.' },
    { cite: '[contrato.md]', kind: 'library', document: 'contrato.md', text: 'Rent…' },
    { cite: '[chat:bbbbbbbb#1]', kind: 'card', chat: ORCAMENTO, title: 'Orçamento', message: 1, text: '900 euros' },
  ]),
];

test('the cite tag is found in text, with the chat and the message', () => {
  const found = [...'Alfama [chat:aaaaaaaa#4] and [chat:bbbbbbbb-2222#12], not [chat:xyz#1].'.matchAll(CHAT_CITE)].map((m) => [m[1], m[2]]);
  assert.deepEqual(found, [
    ['aaaaaaaa', '4'],
    ['bbbbbbbb-2222', '12'],
  ]);
});

test('a citation resolves to the chat the search found', () => {
  const known = citedChats(parts);
  assert.deepEqual([...known.keys()], [VIAGEM, ORCAMENTO]);
  assert.deepEqual(resolveChat('aaaaaaaa', 4, known, []), { id: VIAGEM, title: 'Viagem', message: 4 });
  // Not found by this turn's searches: the sidebar's rows name it.
  assert.deepEqual(resolveChat('cccccccc', 2, known, [{ id: 'cccccccc-3333', title: 'Antigo' }]), { id: 'cccccccc-3333', title: 'Antigo', message: 2 });
  // Unknown, or two chats starting the same way: nothing to open.
  assert.equal(resolveChat('dddddddd', 0, known, []), null);
  assert.equal(
    resolveChat('ee', 0, new Map(), [
      { id: 'ee01', title: 'a' },
      { id: 'ee02', title: 'b' },
    ]),
    null
  );
  // A failed call's output is not JSON.
  assert.equal(citedChats([{ ...parts[0], output: 'There is no project.' } as Part]).size, 0);
});

test('a message is shown by the turn that holds it', () => {
  // user 0; answer 1–3 (a tool call, its result, the answer); user 4; answer 5.
  const turns = [0, 3, 4, 5];
  assert.equal(turnFor(0, turns), 0);
  assert.equal(turnFor(1, turns), 3);
  assert.equal(turnFor(2, turns), 3);
  assert.equal(turnFor(4, turns), 4);
  assert.equal(turnFor(5, turns), 5);
  assert.equal(turnFor(9, turns), null);
});

/** Fake page: records what was opened and scrolled to; turns appear after `loadsAfter` tries. */
function page(turns: Record<string, number[]>, loadsAfter = 0) {
  const log: string[] = [];
  let tries = 0;
  const deps: OpenDeps = {
    open: (id) => log.push(`open ${id}`),
    turnIndexes: (id) => (tries++ >= loadsAfter ? (turns[id] ?? []) : []),
    scrollTo: (i) => log.push(`scroll ${i}`),
    later: (fn) => fn(),
  };
  return { log, deps };
}

test('clicking the citation opens the cited chat at the cited message', () => {
  const target = resolveChat('aaaaaaaa', 2, citedChats(parts), [])!;
  const { log, deps } = page({ [VIAGEM]: [0, 3, 4, 5], [ORCAMENTO]: [0, 1] }, 3);
  openCitation(target, deps);
  // The chat opens first; once its turns are on screen, the answer turn holding message 2.
  assert.deepEqual(log, [`open ${VIAGEM}`, 'scroll 3']);
});

test('a message past the end shows the chat at its end, and a chat that never loads is left open', () => {
  const { log, deps } = page({ [VIAGEM]: [0, 1] });
  openCitation({ id: VIAGEM, title: 'Viagem', message: 40 }, deps);
  assert.deepEqual(log, [`open ${VIAGEM}`, 'scroll 1']);
  const never = page({});
  openCitation({ id: ORCAMENTO, title: 'Orçamento', message: 1 }, never.deps, 5);
  assert.deepEqual(never.log, [`open ${ORCAMENTO}`]);
});
