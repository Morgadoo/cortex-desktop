/**
 * The Library (R2.10): every kind of knowledge is a section of one page, which tabs show in simple
 * and advanced mode, Sources reserved, the Artefactos gallery (R2.12) in place of Resources and
 * Apps, search across kinds, and that the Library is the only way into knowledge outside a project.
 */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { ARTIFACT_SECTION, countsOf, groupBySection, isReserved, LIBRARY_SECTIONS, libraryView, openLibrary, searchLibrary, sectionDef, visibleTabs, type LibraryItem, type LibrarySection } from './library';
import { state } from './state';

test('every kind of the canonical vision is a section that says how to add one', () => {
  // VISAO-CANONICA: memórias, páginas, bibliotecas de ficheiros, instruções, competências, fluxos.
  const kinds: LibrarySection[] = ['memories', 'pages', 'files', 'instructions', 'skills', 'workflows'];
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
  assert.deepEqual(visibleTabs({ advanced: false, counts: {}, current: 'all' }), ['all', 'memories', 'pages', 'files', 'instructions', 'artifacts']);
  assert.deepEqual(visibleTabs({ advanced: false, counts: { skills: 2, workflows: 0 }, current: 'all' }), ['all', 'memories', 'pages', 'files', 'instructions', 'skills', 'artifacts']);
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
    if (file !== 'pages/library.ts') {
      for (const page of ['KnowledgePage', 'SkillsPage', 'LibrariesPage', 'WorkflowsPage', 'GalleryPage']) {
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
    ['shell/search.ts', "openLibrary('workflows')"],
    ['shell/search.ts', "openLibrary('artifacts')"],
  ];
  for (const [file, call] of wayIn) assert.ok(readFileSync(join(APP, file), 'utf8').includes(call), `${file} does not call ${call}`);
});
