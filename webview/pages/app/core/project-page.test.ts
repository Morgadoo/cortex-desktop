/**
 * The project page's rules (R4.1): Tasks and then the canon's five tabs in order, where a project opens, history
 * over tabs, which chats and facts belong to a project, the tab row's keys, and the one way into a
 * project's page.
 */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { defaultTab, isProjectShown, nextTab, openProject, PROJECT_TABS, projectChats, projectMemories, projectScope, projectTab, projectView } from './project-page';
import { projectOpensAtNotebook } from './prefs';
import { back, forward, navigate, state } from './state';

test('only an attached project redirects notebook links to Notes', () => {
  assert.equal(projectTab('notebook', false), 'notebook');
  assert.equal(projectTab('notebook', true), 'notes');
  assert.deepEqual(
    PROJECT_TABS.filter((t) => projectTab(t.id, true) !== t.id).map((t) => t.id),
    ['notebook']
  );
});

test("the ten tabs, Overview first and then the canon's order, each with a label and an icon", () => {
  assert.deepEqual(
    PROJECT_TABS.map((t) => t.id),
    ['overview', 'tasks', 'code', 'agents', 'notebook', 'decisions', 'files', 'notes', 'chats', 'memories']
  );
  assert.equal(PROJECT_TABS.find((t) => t.id === 'decisions')?.label, 'Rules');
  for (const t of PROJECT_TABS) assert.ok(t.label && t.icon, t.id);
  assert.equal(new Set(PROJECT_TABS.map((t) => t.label)).size, PROJECT_TABS.length);
});

test('a project opens at its overview, or at its notebook for who chose that', () => {
  assert.equal(defaultTab(), 'overview');
  assert.deepEqual(projectView('p1'), { kind: 'project', id: 'p1', tab: 'overview' });
  // The advanced preference of the project's settings (design D9 of `project-tasks`).
  const kept = new Map<string, string>();
  const real = globalThis.localStorage;
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v), removeItem: (k: string) => void kept.delete(k) } });
  try {
    projectOpensAtNotebook.set(true);
    assert.deepEqual(projectView('p1'), { kind: 'project', id: 'p1', tab: 'notebook' });
    projectOpensAtNotebook.set(false);
    assert.equal(defaultTab(), 'overview');
  } finally {
    Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: real });
  }
  assert.deepEqual(projectView('p1', 'memories'), { kind: 'project', id: 'p1', tab: 'memories' });
});

test('opening a project selects Projects, and Back and Forward walk its tabs', () => {
  // `navigate` schedules a redraw; there is no window here.
  globalThis.requestAnimationFrame ??= () => 0;
  state.history = [];
  state.future = [];
  navigate({ kind: 'home' });
  assert.equal(state.pillar, 'chat');
  openProject('p1');
  assert.deepEqual(state.view, projectView('p1'));
  assert.equal(state.pillar, 'projects');
  openProject('p1', 'memories');
  back();
  assert.deepEqual(state.view, projectView('p1'), 'Back returns to the previous tab');
  forward();
  assert.deepEqual(state.view, projectView('p1', 'memories'), 'Forward reopens it');
  back();
  back();
  assert.deepEqual(state.view, { kind: 'home' });
  assert.equal(state.pillar, 'chat');
});

test("the Chats tab lists only the project's chats that are not archived, newest first", () => {
  const chat = (id: string, projectId: string | null, updatedAt: string, archived = false) => ({ id, projectId, updatedAt, archived });
  const chats = [
    chat('old', 'trip', '2026-05-01T10:00:00Z'),
    chat('other-project', 'work', '2026-05-03T10:00:00Z'),
    chat('no-project', null, '2026-05-04T10:00:00Z'),
    chat('new', 'trip', '2026-05-02T10:00:00Z'),
    chat('archived', 'trip', '2026-05-05T10:00:00Z', true),
  ];
  assert.deepEqual(
    projectChats(chats, 'trip').map((c) => c.id),
    ['new', 'old']
  );
  assert.deepEqual(projectChats(chats, 'nothing'), []);
});

test('the Memories tab lists the facts scoped to the project, as the remember tool files them', () => {
  assert.equal(projectScope('trip'), 'project:trip');
  const fact = (id: string, scope: string | null | undefined, createdAt: string) => ({ id, scope, createdAt });
  const items = [
    fact('global', undefined, '2026-05-01T10:00:00Z'),
    fact('first', 'project:trip', '2026-05-01T10:00:00Z'),
    fact('agent', 'agent:trip', '2026-05-02T10:00:00Z'),
    fact('other', 'project:work', '2026-05-02T10:00:00Z'),
    fact('second', 'project:trip', '2026-05-03T10:00:00Z'),
    fact('null', null, '2026-05-03T10:00:00Z'),
  ];
  assert.deepEqual(
    projectMemories(items, 'trip').map((m) => m.id),
    ['second', 'first']
  );
});

test('the tab row: arrows wrap, Home and End go to the ends, other keys do nothing', () => {
  assert.equal(nextTab('ArrowRight', 3, 5), 4);
  assert.equal(nextTab('ArrowRight', 4, 5), 0, '→ on the last tab wraps to the first');
  assert.equal(nextTab('ArrowLeft', 0, 5), 4, '← on the first tab wraps to the last');
  assert.equal(nextTab('ArrowLeft', 2, 5), 1);
  assert.equal(nextTab('Home', 3, 5), 0);
  assert.equal(nextTab('End', 1, 5), 4);
  for (const key of ['Enter', ' ', 'ArrowDown', 'Tab', 'a']) assert.equal(nextTab(key, 2, 5), null, key);
  assert.equal(nextTab('ArrowRight', 0, 0), null);
});

test("the sidebar marks a project's row on its page and on a new chat in it", () => {
  assert.equal(isProjectShown(projectView('p1'), 'p1'), true);
  assert.equal(isProjectShown({ kind: 'home', projectId: 'p1' }, 'p1'), true);
  assert.equal(isProjectShown(projectView('p2'), 'p1'), false);
  assert.equal(isProjectShown({ kind: 'home' }, 'p1'), false);
  assert.equal(isProjectShown({ kind: 'chat', id: 'p1' }, 'p1'), false);
});

// The tests are bundled into a temporary folder and run from the repository's root.
const APP = join(cwd(), 'webview', 'pages', 'app');
const sources = () =>
  readdirSync(APP, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith('.ts') && !e.name.endsWith('.test.ts'))
    .map((e) => relative(APP, join(e.parentPath, e.name)).split(sep).join('/'));

test('a project is opened only through openProject, and its page is built only by the router', () => {
  for (const file of sources()) {
    const text = readFileSync(join(APP, file), 'utf8');
    if (file !== 'core/project-page.ts') assert.ok(!/kind:\s*'project'\s*,/.test(text), `${file} builds a project view without openProject`);
    if (file !== 'shell/main.ts' && file !== 'pages/project-home.ts') assert.ok(!/new ProjectHome\(/.test(text), `${file} builds the project page`);
  }
  // Each way into a project opens its page.
  const wayIn: [string, RegExp][] = [
    ['shell/projects.ts', /openProject\(project\.id\)/],
    ['pages/projects.ts', /openProject\(p\.id\)/],
    ['pages/projects.ts', /openProject\(project\.id\)/],
    ['chat/chat-view.ts', /openProject\(project\.id\)/],
  ];
  for (const [file, pattern] of wayIn) assert.match(readFileSync(join(APP, file), 'utf8'), pattern, file);
});
