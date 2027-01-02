import assert from 'node:assert/strict';
import test from 'node:test';

const store = new Map<string, string>();
(globalThis as { localStorage?: unknown }).localStorage = {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
};
const KEY = 'cortex.promptHistory';

/** The program: what it keeps, and what it was asked. */
let kept: string[] = [];
let refuses = false;
let during = () => {};
(globalThis as { window?: unknown }).window = {
  __TAURI__: {
    core: {
      invoke: async (command: string, args: { sent: [string, string][]; old: string[] }) => {
        if (refuses) throw new Error('locked');
        if (command === 'chat_clear_typed') kept = [];
        else {
          kept = [...new Set([...args.sent.map(([text]) => text).reverse(), ...args.old, ...kept])];
          during();
        }
        return kept;
      },
    },
  },
};
const { clearHistory, countSkillUse, promptHistory, refreshHistory, rememberPrompt, skillUses } = await import('./history');

/** Starts from nothing kept anywhere. */
async function empty() {
  refuses = false;
  during = () => {};
  await clearHistory();
  store.clear();
}

test('messages are remembered newest first, once each, and never in this window’s storage', async () => {
  await empty();
  for (const text of ['a', 'b', 'a']) await rememberPrompt(text, 'c');
  assert.deepEqual(promptHistory(), ['a', 'b']);
  assert.equal(store.size, 0);
});

test('what an earlier Cortex kept here goes only once the program has it', async () => {
  await empty();
  store.set(KEY, '["new","old"]');
  refuses = true;
  await refreshHistory();
  assert.deepEqual(promptHistory(), ['new', 'old']);
  assert.equal(store.get(KEY), '["new","old"]');
  refuses = false;
  await refreshHistory();
  assert.deepEqual([promptHistory(), kept, store.size], [['new', 'old'], ['new', 'old'], 0]);
});

test('an earlier Cortex that writes meanwhile keeps its copy until it is taken too', async () => {
  await empty();
  store.set(KEY, '["a"]');
  during = () => store.set(KEY, '["b","a"]');
  await refreshHistory();
  assert.equal(store.get(KEY), '["b","a"]');
  during = () => {};
  await refreshHistory();
  assert.deepEqual([kept.includes('b'), store.size], [true, 0]);
});

test('what cannot be saved waits in memory, is offered, and is saved later', async () => {
  await empty();
  refuses = true;
  await rememberPrompt('first', 'c');
  await rememberPrompt('second', 'c');
  assert.deepEqual([promptHistory(), kept, store.size], [['second', 'first'], [], 0]);
  refuses = false;
  await refreshHistory();
  assert.deepEqual(
    [promptHistory(), kept],
    [
      ['second', 'first'],
      ['second', 'first'],
    ]
  );
});

test('clearing empties the program’s copy and this one, and what is being saved does not come back', async () => {
  await empty();
  store.set(KEY, '["old"]');
  void rememberPrompt('a', 'c');
  await clearHistory();
  await refreshHistory();
  assert.deepEqual([promptHistory(), kept, store.size], [[], [], 0]);
});

test('skill uses count up', async () => {
  await empty();
  for (const name of ['pdf', 'pdf', 'docx']) countSkillUse(name);
  assert.deepEqual(skillUses(), { pdf: 2, docx: 1 });
  assert.equal(store.get('cortex.skillUses'), '{"pdf":2,"docx":1}');
});
