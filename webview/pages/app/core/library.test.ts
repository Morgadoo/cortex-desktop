/**
 * The Library (R2.10): every kind of knowledge is a section of one page, which tabs show in simple
 * and advanced mode, Sources reserved, the Artefactos gallery (R2.12) in place of Resources and
 * Apps, search across kinds, and that the Library is the only way into knowledge outside a project.
 * The project scope (R4.8): which kinds have one, what a project shows, and that the choice is
 * remembered.
 */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import {
  ARTIFACT_SECTION,
  artifactProject,
  countsOf,
  groupBySection,
  hasProjectScope,
  isReserved,
  LIBRARY_SECTIONS,
  startsGroup,
  libraryKey,
  libraryScope,
  libraryView,
  memoryProject,
  openLibrary,
  PROJECT_SCOPED,
  rememberedScope,
  scopeItems,
  searchLibrary,
  sectionDef,
  visibleTabs,
  type LibraryItem,
  type LibrarySection,
} from './library';
import { projectScope } from './project-page';
import { back, state } from './state';

test('every kind of the canonical vision is a section that says how to add one', () => {
  // VISAO-CANONICA: memórias, páginas, bibliotecas de ficheiros, instruções, competências, fluxos.
  const kinds: LibrarySection[] = ['memories', 'instructions', 'pages', 'files', 'notes', 'skills', 'workflows'];
  for (const id of kinds) {
    const def = sectionDef(id);
    assert.equal(def.id, id);
    assert.ok(def.label && def.icon && def.description, id);
    assert.notEqual(def.level, 'reserved', id);
    assert.ok(def.empty.title && def.empty.body.length > 20, `${id} has no empty state`);
    assert.ok(def.empty.action, `${id} has no button to add one`);
  }
  // And nothing else but the Artefactos gallery and Sources.
  assert.deepEqual(
    LIBRARY_SECTIONS.map((s) => s.id),
    [...kinds, ARTIFACT_SECTION, 'sources']
  );
  assert.equal(new Set(LIBRARY_SECTIONS.map((s) => s.label)).size, LIBRARY_SECTIONS.length, 'two sections share a label');
});

test('simple mode shows the essentials and Artifacts, and kinds the user already has', () => {
  assert.deepEqual(visibleTabs({ advanced: false, counts: {}, current: 'all' }), ['all', 'memories', 'instructions', 'pages', 'files', 'notes', 'artifacts']);
  assert.deepEqual(visibleTabs({ advanced: false, counts: { skills: 2, workflows: 0 }, current: 'all' }), ['all', 'memories', 'instructions', 'pages', 'files', 'notes', 'skills', 'artifacts']);
});

test('the tab in use always shows', () => {
  assert.ok(visibleTabs({ advanced: false, counts: {}, current: 'skills' }).includes('skills'));
  assert.ok(visibleTabs({ advanced: false, counts: {}, current: 'workflows' }).includes('workflows'));
});

test('advanced mode shows every section, Sources last', () => {
  const tabs = visibleTabs({ advanced: true, counts: {}, current: 'all' });
  assert.deepEqual(tabs, ['all', ...LIBRARY_SECTIONS.map((s) => s.id)]);
  assert.equal(tabs[tabs.length - 1], 'sources');
});

test('Sources is reserved: hidden in simple mode, disabled, never searched', () => {
  assert.equal(isReserved('sources'), true);
  assert.equal(sectionDef('sources').level, 'reserved');
  assert.equal(sectionDef('sources').empty.action, null);
  assert.ok(!visibleTabs({ advanced: false, counts: { sources: 3 }, current: 'all' }).includes('sources'));
  for (const s of LIBRARY_SECTIONS) if (s.id !== 'sources') assert.equal(isReserved(s.id), false, s.id);
  const items: LibraryItem[] = [{ section: 'sources', id: 's', title: 'Porto open data', detail: '' }];
  assert.deepEqual(searchLibrary(items, 'porto'), []);
});

test('Artifacts is one basic section, after the kinds of knowledge and before Sources', () => {
  assert.equal(ARTIFACT_SECTION, 'artifacts');
  const def = sectionDef('artifacts');
  assert.equal(def.level, 'basic', 'simple mode shows it');
  assert.equal(def.empty.action, null, 'an artifact is made by asking in a chat');
  assert.match(def.empty.body, /in a chat/);
  const order = LIBRARY_SECTIONS.map((s) => s.id);
  assert.equal(order[order.indexOf('artifacts') - 1], 'workflows');
  assert.equal(order[order.indexOf('artifacts') + 1], 'sources');
});

const ITEMS: LibraryItem[] = [
  { section: 'workflows', id: 'w', title: 'Weekly report', detail: 'Collect the numbers for Porto' },
  { section: 'memories', id: 'm1', title: 'I live in Porto', detail: '' },
  { section: 'memories', id: 'm2', title: 'I am vegetarian', detail: '' },
  { section: 'pages', id: 'p1', title: 'Lisbon trip', detail: 'Day two: train to Porto' },
  { section: 'pages', id: 'p2', title: 'Porto trip', detail: 'Hotel near the river' },
  { section: 'files', id: 'f', title: 'Regulation', detail: 'Decisão da ERSE.pdf' },
  { section: 'skills', id: 's', title: 'pdf-forms', detail: 'Fill PDF forms' },
  { section: 'instructions', id: 'instructions', title: 'Be concise.', detail: 'Ana Concise Be concise.' },
];

test('search finds items across kinds, grouped in tab order, title matches first', () => {
  const found = searchLibrary(ITEMS, 'porto');
  assert.deepEqual(
    found.map((i) => i.id),
    ['m1', 'p2', 'p1', 'w']
  );
  assert.deepEqual(
    groupBySection(found).map(([s, list]) => [s, list.length]),
    [
      ['memories', 1],
      ['pages', 2],
      ['workflows', 1],
    ]
  );
});

test('search ignores case and accents, and needs every word', () => {
  assert.deepEqual(
    searchLibrary(ITEMS, 'DECISAO erse').map((i) => i.id),
    ['f']
  );
  assert.deepEqual(
    searchLibrary(ITEMS, 'porto hotel').map((i) => i.id),
    ['p2']
  );
  assert.deepEqual(
    searchLibrary(ITEMS, 'concise').map((i) => i.section),
    ['instructions']
  );
  assert.deepEqual(searchLibrary(ITEMS, '   '), []);
  assert.deepEqual(searchLibrary(ITEMS, 'nothing-like-this'), []);
});

test('counts are per section', () => {
  assert.deepEqual(countsOf(ITEMS), { workflows: 1, memories: 2, pages: 2, files: 1, skills: 1, instructions: 1 });
});

test('openLibrary opens the Library at a tab and keeps the pillar', () => {
  // `navigate` schedules a redraw; there is no window here.
  globalThis.requestAnimationFrame ??= () => 0;
  state.pillar = 'projects';
  openLibrary('files');
  assert.deepEqual(state.view, { kind: 'page', page: 'library', tab: 'files' });
  assert.equal(state.pillar, 'projects');
  assert.deepEqual(libraryView(), { kind: 'page', page: 'library', tab: 'all' });
});

// The tests are bundled into a temporary folder and run from the repository's root.
const APP = join(cwd(), 'webview', 'pages', 'app');
const sources = () =>
  readdirSync(APP, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith('.ts') && !e.name.endsWith('.test.ts'))
    .map((e) => relative(APP, join(e.parentPath, e.name)).split(sep).join('/'));

test('knowledge is reached only through the Library', () => {
  const files = sources();
  for (const file of files) {
    const text = readFileSync(join(APP, file), 'utf8');
    // Only `core/library.ts` names the Library's view; everyone else calls `openLibrary`.
    if (file !== 'core/library.ts') assert.ok(!/page:\s*'library'/.test(text), `${file} opens the Library without openLibrary`);
    // The pages the Library replaced are gone as destinations.
    assert.ok(!/page:\s*'(knowledge|skills|libraries|workflows|resources|apps)'/.test(text), `${file} opens a page the Library replaced`);
    // The kinds' pages are mounted only inside the Library.
    // The one exception: a project's Files tab embeds the gallery, scoped to that project (R4.6).
    if (file !== 'pages/library.ts') {
      for (const page of ['KnowledgePage', 'SkillsPage', 'LibrariesPage', 'WorkflowsPage', 'GalleryPage']) {
        if (page === 'GalleryPage' && file === 'pages/project-files.ts') continue;
        assert.ok(!new RegExp(`new ${page}\\(`).test(text), `${file} builds ${page} outside the Library`);
      }
    }
    // The instructions dialog opens from the Library (and its own module) only.
    if (file !== 'pages/library.ts' && file !== 'pages/instructions.ts') assert.ok(!/\bopenInstructions\(/.test(text), `${file} opens Instructions outside the Library`);
  }
  assert.ok(!files.includes('shell/library-tabs.ts'), 'the interim Library tabs are still there');
  // Resources and Apps folded into the gallery (R2.12): no page of their own, no tab, no way in.
  assert.ok(!files.includes('pages/apps.ts'), 'the Apps page is still there');
  for (const file of files) {
    const text = readFileSync(join(APP, file), 'utf8');
    assert.ok(!/\b(ResourcesPage|AppsPage)\b/.test(text), `${file} still has the Resources or Apps page`);
    assert.ok(!/openLibrary\('(resources|apps)'\)/.test(text), `${file} opens a removed Library tab`);
    if (!file.startsWith('core/generated/')) assert.ok(!/'chat_list_apps'|'chat_outputs', \{ conversationId: null/.test(text), `${file} lists artifacts outside the gallery`);
  }
  // Each way in that existed before opens the Library at its tab.
  const wayIn: [string, string][] = [
    ['shell/sidebar.ts', 'openLibrary()'],
    ['chat/composer/plus-menu.ts', "openLibrary('files')"],
    ['chat/composer/plus-menu.ts', "openLibrary('memories')"],
    ['chat/composer/plus-menu.ts', "openLibrary('workflows')"],
    ['chat/composer/plus-menu.ts', "openLibrary('skills')"],
    ['chat/transcript.ts', "openLibrary('memories')"],
    ['chat/searchmode.ts', "openLibrary('pages')"],
    // Ctrl+K: its items name the tab, and `palette-run.ts` opens it through openLibrary.
    ['shell/palette-items.ts', "{ kind: 'library', tab: 'workflows' }"],
    ['shell/palette-items.ts', "{ kind: 'library', tab: 'artifacts' }"],
    ['shell/palette-run.ts', 'fx.openLibrary(action.tab)'],
  ];
  for (const [file, call] of wayIn) assert.ok(readFileSync(join(APP, file), 'utf8').includes(call), `${file} does not call ${call}`);
});

// ------------------------------------------------------------------ the project scope (R4.8)

/** A local storage in memory, for the scope preference. */
function withStorage(body: () => void) {
  const store = new Map<string, string>();
  const g = globalThis as { localStorage?: unknown };
  const before = g.localStorage;
  g.localStorage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) };
  try {
    body();
  } finally {
    g.localStorage = before;
  }
}

const TRIP = 'lisbon-trip';
const SCOPED: LibraryItem[] = [
  { section: 'memories', id: 'm-trip', title: 'We travel in May', detail: '', project: TRIP },
  { section: 'memories', id: 'm-work', title: 'The budget is due in June', detail: '', project: 'work' },
  { section: 'memories', id: 'm-all', title: 'I live in Porto', detail: '', project: null },
  { section: 'files', id: 'lib-trip', title: 'Trip files', detail: '', project: TRIP },
  { section: 'files', id: 'lib-own', title: 'My papers', detail: '', project: null },
  { section: 'instructions', id: 'instructions', title: 'Be concise', detail: '' },
  { section: 'instructions', id: `instructions:${TRIP}`, title: 'Plan for two adults', detail: '', project: TRIP },
  { section: 'artifacts', id: 'a-trip', title: 'Itinerary', detail: '', project: TRIP },
  { section: 'pages', id: 'p', title: 'Lisbon notes', detail: '' },
  { section: 'skills', id: 's', title: 'trip-planning', detail: '' },
  { section: 'workflows', id: 'w', title: 'Weekly review', detail: '' },
];

test('the kinds that can belong to a project, and the others say so in a sentence', () => {
  assert.deepEqual([...PROJECT_SCOPED], ['memories', 'files', 'instructions', 'artifacts']);
  for (const s of LIBRARY_SECTIONS) {
    if (s.level === 'reserved') continue;
    if (hasProjectScope(s.id)) assert.equal(s.unscoped, null, s.id);
    else assert.ok(s.unscoped && /not kept per project/.test(s.unscoped), `${s.id} does not say it has no project scope`);
  }
});

test('a project scope keeps only that project’s items; everything keeps them all', () => {
  assert.deepEqual(
    scopeItems(SCOPED, TRIP).map((i) => i.id),
    ['m-trip', 'lib-trip', `instructions:${TRIP}`, 'a-trip']
  );
  assert.deepEqual(
    scopeItems(SCOPED, 'work').map((i) => i.id),
    ['m-work']
  );
  assert.deepEqual(scopeItems(SCOPED, 'all'), SCOPED);
  // The counts and the search follow the scope.
  assert.deepEqual(countsOf(scopeItems(SCOPED, TRIP)), { memories: 1, files: 1, instructions: 1, artifacts: 1 });
  assert.deepEqual(searchLibrary(scopeItems(SCOPED, TRIP), 'lisbon'), []);
  assert.deepEqual(
    searchLibrary(scopeItems(SCOPED, 'all'), 'lisbon').map((i) => i.id),
    ['p']
  );
});

test('which project a fact and an artifact belong to', () => {
  assert.equal(memoryProject(projectScope(TRIP)), TRIP);
  assert.equal(memoryProject(null), null);
  assert.equal(memoryProject(undefined), null);
  assert.equal(memoryProject('project:'), null);
  assert.equal(memoryProject('global'), null);
  const chats = [
    { id: 'c1', projectId: TRIP },
    { id: 'c2', projectId: null },
  ];
  assert.equal(artifactProject({ projectId: 'work', chatId: 'c1' }, chats), 'work');
  assert.equal(artifactProject({ projectId: null, chatId: 'c1' }, chats), TRIP);
  assert.equal(artifactProject({ projectId: null, chatId: 'c2' }, chats), null);
  assert.equal(artifactProject({ projectId: null, chatId: 'gone' }, chats), null);
  assert.equal(artifactProject({ projectId: null, chatId: null }, chats), null);
});

test('the scope is part of the view and its key; everything leaves the view as before', () => {
  assert.deepEqual(libraryView('files', 'all'), { kind: 'page', page: 'library', tab: 'files' });
  assert.deepEqual(libraryView('files', TRIP), { kind: 'page', page: 'library', tab: 'files', scope: TRIP });
  assert.equal(libraryKey('files'), 'page:library:files');
  assert.notEqual(libraryKey('files', TRIP), libraryKey('files'));
  assert.notEqual(libraryKey('files', TRIP), libraryKey('files', 'work'));
});

test('the chosen scope is remembered, and a project since deleted reads as everything', () => {
  globalThis.requestAnimationFrame ??= () => 0;
  withStorage(() => {
    state.projects = [{ id: TRIP, name: 'Lisbon trip', instructions: '', tone: '', icon: '', libraryId: null, shareMode: 'off' } as (typeof state.projects)[number]];
    assert.equal(rememberedScope(state.projects), 'all', 'nothing chosen yet');
    // Choosing a project opens it and remembers it...
    openLibrary('memories', TRIP);
    assert.deepEqual(state.view, { kind: 'page', page: 'library', tab: 'memories', scope: TRIP });
    assert.equal(libraryScope.get(), TRIP);
    // ...so any later way in opens the Library in that scope.
    state.view = { kind: 'chat', id: 'x' };
    openLibrary('files');
    assert.deepEqual(state.view, { kind: 'page', page: 'library', tab: 'files', scope: TRIP });
    // Back walks the scope as it walks tabs.
    openLibrary('files', 'all');
    assert.deepEqual(state.view, { kind: 'page', page: 'library', tab: 'files' });
    back();
    assert.deepEqual(state.view, { kind: 'page', page: 'library', tab: 'files', scope: TRIP });
    // Everything is remembered too.
    openLibrary('all', 'all');
    openLibrary('pages');
    assert.deepEqual(state.view, { kind: 'page', page: 'library', tab: 'pages' });
    // A remembered project that no longer exists opens everything.
    libraryScope.set('deleted-project');
    assert.equal(rememberedScope(state.projects), 'all');
    openLibrary();
    assert.deepEqual(state.view, { kind: 'page', page: 'library', tab: 'all' });
    state.projects = [];
  });
});

test('the project page opens the Library in its own scope', () => {
  const text = readFileSync(join(APP, 'pages/project-home.ts'), 'utf8');
  assert.match(text, /title: 'View in Library', onClick: \(\) => openLibrary\('all', this\.id\)/);
  // The Library's scope control is the only other place that chooses a scope.
  for (const file of sources()) {
    if (file === 'pages/project-home.ts' || file === 'pages/library.ts' || file === 'core/library.ts') continue;
    const src = readFileSync(join(APP, file), 'utf8');
    assert.ok(!/openLibrary\([^)]*,/.test(src), `${file} chooses the Library's scope`);
  }
});

test('memories come first, and a separator starts each group: about you, files, abilities, made', () => {
  assert.equal(LIBRARY_SECTIONS[0]!.id, 'memories');
  const tabs = visibleTabs({ advanced: true, counts: {}, current: 'all' });
  const starts = tabs.filter((_, i) => startsGroup(tabs, i));
  assert.deepEqual(starts, ['files', 'skills', 'artifacts']);
  // A group's members sit together.
  const groups = LIBRARY_SECTIONS.map((s) => s.group);
  assert.deepEqual(
    groups,
    [...groups].sort((a, b) => groups.indexOf(a) - groups.indexOf(b))
  );
});
