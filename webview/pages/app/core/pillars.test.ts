/**
 * The navigation by pillars (R2.6): which entries the sidebar shows under which conditions, which
 * pillar each view belongs to, how the pillar follows navigation, and that no Work/Code/Agents
 * mode or Context submenu is left.
 */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { BOTTOM_ENTRIES, codeSessionCount, codeVisible, isLibraryPage, navEntries, palettePillars, PILLARS, pillarOf, pillarView, type ChatPlace, type NavConditions } from './pillars';
import { back, forward, navigate, state } from './state';

const FRESH: NavConditions = { advanced: false, programmer: false, codeSessions: 0 };

test('a fresh install shows Chat, Projects and Agents, and the hubs and Settings at the foot', () => {
  const entries = navEntries(FRESH, 'chat');
  assert.deepEqual(entries.pillars, ['chat', 'projects', 'agents']);
  assert.deepEqual(entries.bottom, ['library', 'connections', 'settings']);
  assert.deepEqual(BOTTOM_ENTRIES, ['library', 'connections', 'settings']);
});

test('Code shows with advanced options, "I\'m a programmer" or a Code session, in the canonical order', () => {
  for (const c of [
    { ...FRESH, advanced: true },
    { ...FRESH, programmer: true },
    { ...FRESH, codeSessions: 1 },
  ]) {
    assert.equal(codeVisible(c), true, JSON.stringify(c));
    assert.deepEqual(navEntries(c, 'chat').pillars, ['chat', 'projects', 'code', 'agents']);
  }
  assert.equal(codeVisible(FRESH), false);
  assert.deepEqual([...PILLARS], ['chat', 'projects', 'code', 'agents']);
});

test("R2.7: Code shows in exactly the canon's three ways, each on its own", () => {
  // Advanced options, "I'm a programmer", a repository opened (a Code session): each alone.
  assert.equal(codeVisible({ ...FRESH, advanced: true }), true);
  assert.equal(codeVisible({ ...FRESH, programmer: true }), true);
  assert.equal(codeVisible({ ...FRESH, codeSessions: codeSessionCount([{ workdir: '/home/me/repo' }]) }), true);
  // None of them: hidden, whatever chats exist outside Code.
  assert.equal(codeVisible({ ...FRESH, codeSessions: codeSessionCount([{ workdir: null }, {}, { workdir: '' }]) }), false);
});

test('a Code session is a chat with a working folder, archived or not', () => {
  const chats = [
    { workdir: '/home/me/repo', archived: true },
    { workdir: null, archived: false },
    { workdir: '/home/me/notes', archived: false },
  ];
  assert.equal(codeSessionCount(chats), 2);
  assert.equal(codeSessionCount(chats.slice(0, 1)), 1);
  assert.equal(codeSessionCount([]), 0);
});

test('Ctrl+K offers the pillars the sidebar shows: no Code while its entry is hidden', () => {
  assert.deepEqual(palettePillars(FRESH, 'chat'), ['chat', 'projects', 'agents']);
  for (const c of [
    { ...FRESH, advanced: true },
    { ...FRESH, programmer: true },
    { ...FRESH, codeSessions: 3 },
  ]) {
    assert.deepEqual(palettePillars(c, 'agents'), ['chat', 'projects', 'code', 'agents'], JSON.stringify(c));
  }
  // Reached by its shortcut, Code is the pillar in use and the palette offers it too.
  assert.deepEqual(palettePillars(FRESH, 'code'), ['chat', 'projects', 'code', 'agents']);
  for (const current of PILLARS) for (const c of [FRESH, { ...FRESH, programmer: true }]) assert.deepEqual(palettePillars(c, current), navEntries(c, current).pillars);
});

test('Ctrl+K builds its pillar actions from the same conditions as the sidebar', () => {
  const read = (file: string) => readFileSync(join(cwd(), 'webview/pages/app/shell', file), 'utf8');
  assert.match(read('search.ts'), /palettePillars\(navConditions\(\), state\.pillar\)/);
  assert.match(read('sidebar.ts'), /navEntries\(navConditions\(\), state\.pillar\)/);
  // No pillar action listed by hand next to them.
  assert.ok(!read('search.ts').includes("openPillar('code')"));
});

test('Code shows while it is the pillar in use, even when its entry would be hidden', () => {
  assert.deepEqual(navEntries(FRESH, 'code').pillars, ['chat', 'projects', 'code', 'agents']);
});

test('the navigation is the same whichever pillar is in use', () => {
  const c = { ...FRESH, advanced: true };
  const drawn = PILLARS.map((p) => JSON.stringify(navEntries(c, p)));
  assert.equal(new Set(drawn).size, 1);
});

const CHATS: ChatPlace[] = [
  { id: 'plain' },
  { id: 'code', workdir: '/repo' },
  { id: 'agent', agentId: 'a1' },
  { id: 'project', projectId: 'p1' },
  { id: 'agent-in-project', agentId: 'a1', projectId: 'p1' },
  { id: 'code-for-agent', workdir: '/repo', agentId: 'a1' },
];

test('each view belongs to its pillar, or to none', () => {
  const cases: [Parameters<typeof pillarOf>[0], ReturnType<typeof pillarOf>][] = [
    [{ kind: 'home' }, 'chat'],
    [{ kind: 'home', code: true }, 'code'],
    [{ kind: 'home', projectId: 'p1' }, 'projects'],
    [{ kind: 'home', agentId: 'a1' }, 'agents'],
    [{ kind: 'chat', id: 'plain' }, 'chat'],
    [{ kind: 'chat', id: 'code' }, 'code'],
    [{ kind: 'chat', id: 'agent' }, 'agents'],
    [{ kind: 'chat', id: 'project' }, 'projects'],
    [{ kind: 'chat', id: 'agent-in-project' }, 'agents'],
    [{ kind: 'chat', id: 'code-for-agent' }, 'code'],
    [{ kind: 'chat', id: 'unknown' }, null],
    [{ kind: 'agent', id: 'a1' }, 'agents'],
    [{ kind: 'compare', prompt: '', columns: [] }, 'chat'],
    [{ kind: 'page', page: 'agents' }, 'agents'],
    [{ kind: 'page', page: 'scheduled' }, 'agents'],
    [{ kind: 'page', page: 'projects' }, 'projects'],
    [{ kind: 'page', page: 'chats' }, 'chat'],
    [{ kind: 'page', page: 'connections' }, null],
    [{ kind: 'page', page: 'library' }, null],
    [{ kind: 'page', page: 'library', tab: 'skills' }, null],
    [{ kind: 'project', id: 'p1' }, 'projects'],
    [{ kind: 'project', id: 'p1', tab: 'memories' }, 'projects'],
  ];
  for (const [view, pillar] of cases) assert.equal(pillarOf(view, CHATS), pillar, JSON.stringify(view));
});

test('choosing a pillar opens a view of that pillar', () => {
  for (const p of PILLARS) assert.equal(pillarOf(pillarView(p), CHATS), p);
  assert.deepEqual(pillarView('code'), { kind: 'home', code: true });
});

test('Library is one page, current on any of its tabs', () => {
  assert.equal(isLibraryPage({ kind: 'page', page: 'library' }), true);
  assert.equal(isLibraryPage({ kind: 'page', page: 'library', tab: 'skills' }), true);
  assert.equal(isLibraryPage({ kind: 'page', page: 'connections' }), false);
  assert.equal(isLibraryPage({ kind: 'home' }), false);
});

test('the pillar follows navigation; pages outside the pillars keep it; back restores it', () => {
  // `navigate` schedules a redraw; there is no window here.
  globalThis.requestAnimationFrame ??= () => 0;
  state.conversations = [{ id: 'code', workdir: '/repo' }, { id: 'plain' }] as typeof state.conversations;
  navigate({ kind: 'home' });
  assert.equal(state.pillar, 'chat');
  navigate({ kind: 'chat', id: 'code' });
  assert.equal(state.pillar, 'code', 'a Code session selects Code');
  navigate({ kind: 'page', page: 'connections' });
  assert.equal(state.pillar, 'code', 'Ligações keeps the pillar');
  navigate({ kind: 'page', page: 'library', tab: 'memories' });
  assert.equal(state.pillar, 'code', 'Library keeps the pillar');
  navigate({ kind: 'page', page: 'agents' });
  assert.equal(state.pillar, 'agents');
  back();
  back();
  back();
  assert.equal(state.pillar, 'code');
  back();
  assert.equal(state.pillar, 'chat');
  forward();
  assert.equal(state.pillar, 'code');
  state.conversations = [];
});

test('choosing Code from a board opens the unfiltered home', () => {
  globalThis.requestAnimationFrame ??= () => 0;
  navigate({ kind: 'board', repoId: 'other' });
  navigate(pillarView('code'));
  assert.deepEqual(state.view, { kind: 'home', code: true });
});

// The tests are bundled into a temporary folder and run from the repository's root.
const APP = join(cwd(), 'webview', 'pages', 'app');
const sources = () =>
  readdirSync(APP, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith('.ts') && !e.name.endsWith('.test.ts'))
    .map((e) => relative(APP, join(e.parentPath, e.name)).split(sep).join('/'));

test('no sidebar mode and no Context submenu are left', () => {
  for (const file of sources()) {
    const text = readFileSync(join(APP, file), 'utf8');
    assert.ok(!/state\.mode\b/.test(text), `${file} reads state.mode`);
    assert.ok(!/\bcontextOpen\b/.test(text), `${file} keeps the Context submenu open`);
    assert.ok(!/\bswitchMode\b/.test(text), `${file} switches a sidebar mode`);
  }
  const sidebar = readFileSync(join(APP, 'shell/sidebar.ts'), 'utf8');
  for (const gone of ['mode-switch', 'subnav', "'Context'", "'Apps'"]) assert.ok(!sidebar.includes(gone), `the sidebar still has ${gone}`);
  const css = readFileSync(join(cwd(), 'webview', 'styles', 'app', 'shell', 'sidebar.css'), 'utf8');
  assert.ok(!css.includes('.mode-switch') && !css.includes('.subnav'), 'the sidebar styles keep the mode switch or the submenu');
});
