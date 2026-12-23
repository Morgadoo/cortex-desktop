/**
 * The command palette (U2-11) without the window: every source appears, the ranking (exact and
 * prefix first, then recent, then fuzzy), the empty query, `#tag`, translated matching, what each
 * action does with its toast and Undo ("Run now" among them), confidential chats (R5.10), and that
 * none of it reaches the network.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { Agent, ConversationSummary, Project, ProjectTask, Task, TaskRef } from '../core/generated/ipc';
import { fold } from '../core/fold';
import { Match, matchItem, type PaletteInput, type PaletteItem, paletteSections, pushRecent, rank, withAction } from './palette-model';
import { addTaskItem, paletteItems } from './palette-items';
import { type PaletteEffects, runPalette } from './palette-run';

const chat = (id: string, over: Partial<ConversationSummary> = {}): ConversationSummary =>
  ({ id, title: `Chat ${id}`, archived: false, pinned: false, tags: [], bookmarks: [], confidential: false, updatedAt: '2026-12-17T10:00:00Z', ...over }) as unknown as ConversationSummary;
const agent = (id: string, name: string): Agent => ({ id, name, avatar: '', description: '' }) as unknown as Agent;
const task = (id: string, title: string, agentId: string | null): Task => ({ id, title, agentId }) as unknown as Task;
const project = (id: string, name: string): Project => ({ id, name }) as unknown as Project;
const todo = (projectId: string, id: string, title: string): TaskRef => ({ projectId, task: { id, title, status: 'open' } as unknown as ProjectTask });

function input(over: Partial<PaletteInput> = {}): PaletteInput {
  return {
    conversations: [chat('a', { title: 'Trip to Lisbon' }), chat('b', { title: 'Morning notes', pinned: true }), chat('c', { title: 'Old plans', archived: true, tags: ['travel'] })],
    projects: [project('p1', 'Clientes 2027')],
    agents: [agent('g1', 'Resumo da manhã')],
    tasks: [task('t1', 'Morning summary', 'g1')],
    todos: [todo('p1', 'k1', 'Send the invoice to Ana'), todo('', 'k2', 'Call the dentist')],
    taskTarget: { projectId: '', name: null },
    pillars: ['chat', 'projects', 'agents'],
    advanced: false,
    privateOn: false,
    fullWidth: false,
    dark: false,
    settings: [{ id: 'theme', section: 'appearance', label: 'Theme', keywords: 'dark light mode', sectionLabel: 'Appearance' }],
    ...over,
  };
}

const english = (_text: string): string | null => null;
/** A few Portuguese translations, as the catalog would give them. */
const pt: Record<string, string> = { 'Run now': 'Correr agora', Activity: 'Atividade', 'Full width': 'Largura total', Settings: 'Definições', Theme: 'Tema', Agents: 'Agentes' };
const portuguese = (text: string) => pt[text] ?? null;

const ids = (shown: { items: PaletteItem[] }[]) => shown.flatMap((s) => s.items.map((i) => i.id));
const first = (query: string, recent: string[] = [], tr = english) => ids(paletteSections(paletteItems(input()), query, recent, tr))[0];

test('every source appears: chats, projects, agents, their tasks, pages, settings and actions', () => {
  const items = paletteItems(input());
  for (const id of [
    'chat:a',
    'chat:c',
    'project:p1',
    'agent:g1',
    'task:t1',
    'page:activity',
    'page:scheduled',
    'page:settings',
    'setting:theme',
    'cmd:newChat',
    'cmd:newProject',
    'cmd:newAgent',
    'cmd:togglePrivate',
    'cmd:toggleWidth',
    'cmd:themeDark',
    'cmd:themeSystem',
  ])
    assert.ok(
      items.some((i) => i.id === id),
      id
    );
  assert.equal(first('clientes'), 'project:p1');
  assert.equal(first('resumo'), 'agent:g1');
  assert.equal(first('morning sum'), 'task:t1');
  assert.equal(first('theme'), 'setting:theme');
  assert.equal(first('new project'), 'cmd:newProject');
  assert.equal(first('full width'), 'cmd:toggleWidth');
});

test('the pillars follow the sidebar: no Code entry while it is hidden', () => {
  assert.ok(!paletteItems(input()).some((i) => i.id === 'page:code'));
  assert.ok(paletteItems(input({ pillars: ['chat', 'projects', 'code', 'agents'] })).some((i) => i.id === 'page:code'));
});

test('a task runs now; its agent opens, and Mod+Enter chats with it', () => {
  const items = paletteItems(input());
  const t = items.find((i) => i.id === 'task:t1')!;
  assert.deepEqual(t.run, { kind: 'runTask', id: 't1', title: 'Morning summary' });
  assert.equal(t.verb, 'Run now');
  assert.equal(t.detail, 'Resumo da manhã');
  const a = items.find((i) => i.id === 'agent:g1')!;
  assert.deepEqual(a.run, { kind: 'agent', id: 'g1' });
  assert.deepEqual(a.alt?.run, { kind: 'agentChat', id: 'g1' });
  // "Correr" finds the task in Portuguese, by its verb.
  assert.equal(first('correr', [], portuguese), 'task:t1');
  assert.equal(first('correr morning', [], portuguese), 'task:t1');
  // The verb starts the title: a word-start match elsewhere does not rank above it.
  const busy = input({ settings: [{ id: 'code-tasks-at-once' as never, section: 'tools', label: 'Code tasks running at once', keywords: '', sectionLabel: 'Tools' }] });
  assert.equal(ids(paletteSections(paletteItems(busy), 'run', [], english))[0], 'task:t1');
});

test('a setting opens at its row; the switches name what they will do', () => {
  const items = paletteItems(input());
  assert.deepEqual(items.find((i) => i.id === 'setting:theme')!.run, { kind: 'settings', section: 'appearance', setting: 'theme' });
  assert.equal(items.find((i) => i.id === 'cmd:togglePrivate')!.title, 'Turn Private on');
  assert.equal(paletteItems(input({ privateOn: true })).find((i) => i.id === 'cmd:togglePrivate')!.title, 'Turn Private off');
  assert.equal(paletteItems(input({ privateOn: null })).find((i) => i.id === 'cmd:togglePrivate')!.title, 'Switch Private on or off');
  assert.equal(paletteItems(input({ fullWidth: true })).find((i) => i.id === 'cmd:toggleWidth')!.title, 'Normal width');
});

test('matching: exact, prefix, a word, every word, contained, fuzzy, accents and case', () => {
  const item: PaletteItem = { id: 'x', section: 'pages', title: 'Recently deleted', own: false, icon: 'trash', keywords: ['bin'], run: { kind: 'page', page: 'activity' } };
  assert.equal(matchItem(item, 'recently deleted', english), Match.Exact);
  assert.equal(matchItem(item, 'rec', english), Match.Prefix);
  assert.equal(matchItem(item, 'del', english), Match.WordPrefix);
  assert.equal(matchItem(item, 'bin rec', english), Match.WordsPrefix);
  assert.equal(matchItem(item, 'ntly', english), Match.Contains);
  assert.equal(matchItem(item, 'rcdl', english), Match.Fuzzy);
  assert.equal(matchItem(item, 'zzz', english), Match.None);
  assert.equal(fold('Ações'), 'acoes');
  assert.equal(matchItem({ ...item, title: 'Ações' }, 'acoes', english), Match.Exact);
});

test('ranking: exact and prefix first, then what was chosen recently, then fuzzy', () => {
  const make = (id: string, title: string): PaletteItem => ({ id, section: 'pages', title, own: false, icon: 'grid', keywords: [], run: { kind: 'page', page: 'activity' } });
  const items = [make('fuzzy', 'Stats of a Report'), make('recent', 'Old stash report'), make('prefix', 'Status'), make('exact', 'Sta')];
  assert.deepEqual(
    rank(items, 'sta', [], english).map((i) => i.id),
    ['exact', 'prefix', 'fuzzy', 'recent']
  );
  // A recent choice moves above weaker matches, never above an exact or prefix one.
  const fuzzyVsRecent = [make('fuzzy', 'Sxtxaxr'), make('recent', 'xx star xx'), make('prefix', 'Starter')];
  assert.deepEqual(
    rank(fuzzyVsRecent, 'star', ['recent'], english).map((i) => i.id),
    ['prefix', 'recent', 'fuzzy']
  );
  // Among equal matches the newer chat comes first.
  const chats = paletteItems(input({ conversations: [chat('old', { title: 'Plan A', updatedAt: '2026-01-01T00:00:00Z' }), chat('new', { title: 'Plan B', updatedAt: '2026-12-01T00:00:00Z' })] }));
  assert.deepEqual(
    rank(chats, 'plan', [], english)
      .filter((i) => i.section === 'chats')
      .map((i) => i.id),
    ['chat:new', 'chat:old']
  );
});

test('sections come in the order of their best match, a few rows each', () => {
  const many = input({ conversations: Array.from({ length: 12 }, (_, i) => chat(`c${i}`, { title: `Budget ${i}` })) });
  const shown = paletteSections(paletteItems(many), 'budget', [], english);
  assert.equal(shown[0]!.section, 'chats');
  assert.equal(shown[0]!.items.length, 5);
});

test('an empty query shows recent choices, pinned and newest chats, and a few actions; never settings or archived chats', () => {
  const recent = pushRecent(pushRecent([], 'task:t1'), 'project:p1');
  assert.deepEqual(recent, ['project:p1', 'task:t1']);
  const shown = paletteSections(paletteItems(input()), '', recent, english);
  assert.deepEqual(
    shown.map((s) => s.section),
    ['recent', 'pinned', 'chats', 'actions']
  );
  assert.deepEqual(
    shown[0]!.items.map((i) => i.id),
    ['project:p1', 'task:t1']
  );
  assert.deepEqual(
    shown[1]!.items.map((i) => i.id),
    ['chat:b']
  );
  const all = ids(shown);
  assert.ok(!all.includes('chat:b') || all.indexOf('chat:b') === all.lastIndexOf('chat:b'), 'a pinned chat shows once');
  assert.ok(!all.includes('chat:c'), 'archived chats only when asked');
  assert.ok(!all.some((id) => id.startsWith('setting:')));
  assert.ok(all.includes('cmd:newChat') && all.includes('cmd:togglePrivate') && all.includes('cmd:toggleWidth'));
  // A recent id that no longer exists is skipped.
  assert.equal(paletteSections(paletteItems(input()), '', ['chat:gone'], english)[0]!.section, 'pinned');
  assert.deepEqual(pushRecent(['a', 'b', 'c'], 'c', 2), ['c', 'a']);
});

test('#tag lists the tagged chats', () => {
  assert.deepEqual(ids(paletteSections(paletteItems(input()), '#trav', [], english)), ['chat:c']);
  assert.deepEqual(paletteSections(paletteItems(input()), '#none', [], english), []);
});

test('a confidential chat shows its title on its own row only, and lends no bookmark text (R5.10)', () => {
  const secret = chat('s', { title: 'Salary review', confidential: true, bookmarks: [[2, 'the numbers']] } as Partial<ConversationSummary>);
  const open = chat('o', { title: 'Open chat', bookmarks: [[1, 'a public line']] } as Partial<ConversationSummary>);
  const items = paletteItems(input({ conversations: [secret, open] }));
  const shown = items.filter((i) => i.title === 'Salary review');
  assert.deepEqual(
    shown.map((i) => i.id),
    ['chat:s']
  );
  assert.equal(shown[0]!.detail, undefined);
  assert.ok(!items.some((i) => i.detail === 'the numbers'));
  assert.ok(items.some((i) => i.id === 'mark:o:1' && i.detail === 'a public line'));
  // Not found by its bookmark's words either.
  assert.ok(!ids(paletteSections(items, 'numbers', [], english)).includes('mark:s:2'));
});

/** Effects that record what was called. */
function recorder(theme: 'light' | 'dark' | 'system' = 'light', privateOn = false) {
  const calls: string[] = [];
  let undo: (() => void) | null = null;
  const fx: PaletteEffects = {
    navigate: (v) => calls.push(`navigate ${JSON.stringify(v)}`),
    openProject: (id) => calls.push(`project ${id}`),
    openPillar: (p) => calls.push(`pillar ${p}`),
    openLibrary: (t) => calls.push(`library ${t}`),
    openConnections: (g) => calls.push(`connections ${g}`),
    openSettings: (s, id) => calls.push(`settings ${s} ${id}`),
    openChatAt: (id, i) => calls.push(`chatAt ${id} ${i}`),
    newChat: () => calls.push('newChat'),
    newProject: () => calls.push('newProject'),
    newAgent: () => calls.push('newAgent'),
    searchAll: () => calls.push('searchAll'),
    archived: () => calls.push('archived'),
    whatsNew: () => calls.push('whatsNew'),
    toggleAdvanced: () => calls.push('advanced'),
    toggleSidebar: () => calls.push('sidebar'),
    toggleWidth: () => calls.push('width'),
    runTask: async (id) => void calls.push(`run ${id}`),
    openTasks: (id, focusAdd) => calls.push(`tasks ${JSON.stringify(id)}${focusAdd ? ' add' : ''}`),
    addTask: async (id, title) => {
      calls.push(`add ${JSON.stringify(id)} ${title}`);
      return 'new1';
    },
    removeTask: async (id, task) => void calls.push(`remove ${JSON.stringify(id)} ${task}`),
    privateOn: async () => privateOn,
    setPrivate: async (on) => {
      privateOn = on;
      calls.push(`private ${on}`);
    },
    theme: () => theme,
    setTheme: (t) => {
      theme = t;
      calls.push(`theme ${t}`);
    },
    toast: (m) => calls.push(`toast ${m}`),
    undoToast: (m, u) => {
      undo = u;
      calls.push(`undoToast ${m}`);
    },
  };
  return { calls, fx, undo: () => undo?.() };
}

test('Run now runs the task and says so; a failed run says nothing more', async () => {
  const r = recorder();
  const t = paletteItems(input()).find((i) => i.id === 'task:t1')!;
  await runPalette(t.run, r.fx);
  assert.deepEqual(r.calls, ['run t1', 'toast Running “Morning summary”. It will appear in your chats.']);
  const failing = recorder();
  failing.fx.runTask = async () => {
    throw new Error('This task is already running.');
  };
  let failed = false;
  await runPalette(t.run, failing.fx).catch(() => (failed = true));
  assert.ok(failed);
  assert.deepEqual(failing.calls, []);
});

test('Privado and the theme switch, say so, and Undo puts them back', async () => {
  const p = recorder('light', false);
  await runPalette({ kind: 'command', command: 'togglePrivate' }, p.fx);
  assert.deepEqual(p.calls, ['private true', 'undoToast Private is on: your messages stay on this computer.']);
  p.undo();
  await Promise.resolve();
  assert.equal(p.calls[p.calls.length - 1], 'private false');
  const t = recorder('light');
  await runPalette({ kind: 'command', command: 'themeDark' }, t.fx);
  assert.deepEqual(t.calls, ['theme dark', 'undoToast Dark theme on.']);
  t.undo();
  assert.equal(t.calls[t.calls.length - 1], 'theme light');
});

test('every other action does what it names', async () => {
  const r = recorder();
  const items = paletteItems(input({ pillars: ['chat', 'projects', 'code', 'agents'] }));
  const run = (id: string, alt = false) => {
    const item = items.find((i) => i.id === id)!;
    return runPalette(alt ? item.alt!.run : item.run, r.fx);
  };
  for (const id of [
    'cmd:newChat',
    'cmd:newProject',
    'cmd:newAgent',
    'cmd:toggleWidth',
    'cmd:toggleAdvanced',
    'cmd:toggleSidebar',
    'cmd:searchAll',
    'cmd:archived',
    'cmd:whatsNew',
    'chat:a',
    'project:p1',
    'agent:g1',
    'page:agents',
    'page:activity',
    'page:memories',
    'page:web-search',
    'setting:theme',
  ])
    await run(id);
  await run('agent:g1', true);
  await run('task:t1', true);
  assert.deepEqual(r.calls, [
    'newChat',
    'newProject',
    'newAgent',
    'width',
    'advanced',
    'sidebar',
    'searchAll',
    'archived',
    'whatsNew',
    'navigate {"kind":"chat","id":"a"}',
    'project p1',
    'navigate {"kind":"agent","id":"g1"}',
    'pillar agents',
    'navigate {"kind":"page","page":"activity"}',
    'library memories',
    'connections web-search',
    'settings appearance theme',
    'navigate {"kind":"home","agentId":"g1"}',
    'navigate {"kind":"page","page":"scheduled"}',
  ]);
});

test('building, ranking and running items never fetch', async () => {
  const real = globalThis.fetch;
  let fetched = 0;
  globalThis.fetch = (() => {
    fetched++;
    return Promise.reject(new Error('no network'));
  }) as typeof fetch;
  try {
    const items = paletteItems(input());
    for (const q of ['', 'a', 'run', '#travel', 'zzz']) paletteSections(items, q, [], english);
    const r = recorder();
    for (const item of items) await runPalette(item.run, r.fx);
  } finally {
    globalThis.fetch = real;
  }
  assert.equal(fetched, 0);
});

test('fuzzy matches fill a short list only, and the theme in use is never offered unasked', () => {
  const make = (id: string, title: string): PaletteItem => ({ id, section: 'pages', title, own: false, icon: 'grid', keywords: [], run: { kind: 'page', page: 'activity' } });
  const real = ['Tema', 'Tema a', 'Tema b', 'Tema c', 'Tema d'].map((t, i) => make(`real${i}`, t));
  const noise = make('noise', 'Terminal manager');
  assert.ok(!ids(paletteSections([...real, noise], 'tema', [], english)).includes('noise'));
  assert.ok(ids(paletteSections([real[0]!, noise], 'tema', [], english)).includes('noise'));
  const dark = paletteItems(input({ dark: true }));
  const shown = ids(paletteSections(dark, '', ['cmd:themeDark'], english));
  assert.ok(!shown.includes('cmd:themeDark'));
  assert.ok(shown.includes('cmd:themeLight'));
});

test('tasks are found by title, with their list, and Enter opens the list (R4.9)', async () => {
  const items = paletteItems(input());
  assert.equal(first('invoice'), 'todo:p1:k1');
  assert.equal(first('dentist'), 'todo::k2');
  const inProject = items.find((i) => i.id === 'todo:p1:k1')!;
  assert.equal(inProject.section, 'tasks');
  assert.deepEqual([inProject.detail, inProject.detailOwn], ['Clientes 2027', true]);
  assert.deepEqual([items.find((i) => i.id === 'todo::k2')!.detail, items.find((i) => i.id === 'todo::k2')!.detailOwn], ['Your tasks', false]);
  // Only when asked: an empty query does not list every task.
  assert.ok(!ids(paletteSections(items, '', [], english)).some((id) => id.startsWith('todo:')));
  // A list whose project is gone is not offered.
  assert.ok(!paletteItems(input({ todos: [todo('gone', 'k3', 'Lost task')] })).some((i) => i.id === 'todo:gone:k3'));
  const r = recorder();
  await runPalette(inProject.run, r.fx);
  await runPalette(items.find((i) => i.id === 'todo::k2')!.run, r.fx);
  assert.deepEqual(r.calls, ['tasks "p1"', 'tasks ""']);
});

test("New task opens the list of the project on screen, else the person's own, with its field ready", async () => {
  const own = paletteItems(input()).find((i) => i.id === 'cmd:newTask')!;
  assert.equal(own.detail, 'Your tasks');
  assert.ok(ids(paletteSections(paletteItems(input()), '', [], english)).includes('cmd:newTask'), 'offered with an empty query');
  assert.equal(first('new task'), 'cmd:newTask');
  const inProject = paletteItems(input({ taskTarget: { projectId: 'p1', name: 'Clientes 2027' } })).find((i) => i.id === 'cmd:newTask')!;
  assert.deepEqual([inProject.detail, inProject.detailOwn], ['Clientes 2027', true]);
  const r = recorder();
  await runPalette(own.run, r.fx);
  await runPalette(inProject.run, r.fx);
  assert.deepEqual(r.calls, ['tasks "" add', 'tasks "p1" add']);
});

test('words typed can be added as a task, last among the actions, with Undo', async () => {
  assert.equal(addTaskItem('', { projectId: '', name: null }), null);
  assert.equal(addTaskItem('a', { projectId: '', name: null }), null);
  assert.equal(addTaskItem('#travel', { projectId: '', name: null }), null);
  const add = addTaskItem('  buy bread ', { projectId: 'p1', name: 'Clientes 2027' })!;
  assert.equal(add.title, 'buy bread');
  const items = paletteItems(input());
  const shown = withAction(paletteSections(items, 'new', [], english), add);
  const actions = shown.find((s) => s.section === 'actions')!;
  assert.equal(actions.items[actions.items.length - 1]!.id, 'cmd:addTask');
  assert.equal(ids(shown).filter((id) => id === 'cmd:addTask').length, 1);
  // Nothing else matches: it is the only row, so Enter adds it.
  assert.deepEqual(ids(withAction(paletteSections(items, 'qqzzxx', [], english), add)), ['cmd:addTask']);
  const r = recorder();
  await runPalette(add.run, r.fx);
  assert.deepEqual(r.calls, ['add "p1" buy bread', 'undoToast Added to Clientes 2027: “buy bread”.']);
  r.undo();
  await Promise.resolve();
  assert.equal(r.calls[r.calls.length - 1], 'remove "p1" new1');
  const mine = recorder();
  await runPalette(addTaskItem('call Rui', { projectId: '', name: null })!.run, mine.fx);
  assert.deepEqual(mine.calls, ['add "" call Rui', 'undoToast Added to your tasks: “call Rui”.']);
});
