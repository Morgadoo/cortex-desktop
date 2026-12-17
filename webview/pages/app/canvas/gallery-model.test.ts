/**
 * The Artefactos gallery (R2.12): type names, the type filter with counts, search over title,
 * excerpt and source, sort by date, where an artifact came from, the Create menu in simple and
 * advanced mode, and the delete question.
 */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import {
  codeLines,
  createTypes,
  deleteBody,
  deleteQuestion,
  filterGallery,
  GALLERY_KINDS,
  galleryView,
  gridOf,
  isSkill,
  kindCounts,
  typeOptions,
  kindLabel,
  needsSource,
  originChoices,
  agentChoices,
  takeWantedOrigin,
  wantOrigin,
  pageBody,
  previewKey,
  previewKind,
  shownCount,
  sourceLabel,
  timeLine,
  type GalleryItem,
} from './gallery-model';
import type { TaskOrigin } from '../core/generated/ipc';
import { kindOf } from './artifact-model';

function item(id: string, over: Partial<GalleryItem> = {}): GalleryItem {
  return {
    id,
    artifactType: 'document',
    title: id,
    chatId: null,
    projectId: null,
    copied: false,
    created: '2026-12-01T10:00:00Z',
    modified: '2026-12-01T10:00:00Z',
    opened: null,
    versions: 1,
    bytes: 10,
    excerpt: '',
    task: null,
    imported: null,
    classification: 'internal',
    agentRun: null,
    ...over,
  };
}

const ITEMS: GalleryItem[] = [
  item('budget', { title: 'Orçamento da loja', excerpt: 'Rendas e salários', modified: '2026-12-10T09:00:00Z', chatId: 'c1' }),
  item('deck', { artifactType: 'slides', title: 'Kick-off', excerpt: 'Agenda for Monday', modified: '2026-12-12T09:00:00Z', chatId: 'c2' }),
  item('letter', { title: 'Draft letter', modified: '2026-12-05T09:00:00Z', chatId: 'gone' }),
  item('notes', { title: 'Notes', excerpt: 'loja nova', modified: '2026-12-11T09:00:00Z' }),
  item('fox', { artifactType: 'image', title: 'Fox', modified: '2026-12-01T09:00:00Z', chatId: 'c1' }),
];

const CHATS = [
  { id: 'c1', title: 'Shop plans', projectId: 'p1' },
  { id: 'c2', title: 'Team', projectId: null },
];
const PROJECTS = [{ id: 'p1', name: 'Renovation' }];

test('every kind the artifact panel opens has a name and an icon in the gallery', () => {
  for (const type of ['document', 'slides', 'sheet', 'app', 'diagram', 'code', 'image'] as const) {
    assert.equal(kindOf(type), type);
    const def = GALLERY_KINDS.find((k) => k.type === type);
    assert.ok(def?.label && def.many && def.icon, type);
  }
  assert.equal(kindLabel('slides'), 'Presentation');
  assert.equal(kindLabel('document'), 'Document');
  assert.equal(new Set(GALLERY_KINDS.map((k) => k.type)).size, GALLERY_KINDS.length);
});

test('the type filter lists only the types the user has, with counts', () => {
  assert.deepEqual(
    kindCounts(ITEMS).map((c) => [c.kind, c.label, c.count]),
    [
      ['all', 'All', 5],
      ['document', 'Documents', 3],
      ['slides', 'Presentations', 1],
      ['image', 'Images', 1],
    ]
  );
  assert.deepEqual(
    kindCounts([]).map((c) => c.kind),
    ['all']
  );
});

test('skills are listed only under their own Type choice, with where they came from', () => {
  const skill = item('report-skill', { artifactType: 'skill', title: 'weekly-report', chatId: 'c2', modified: '2026-12-13T09:00:00Z' });
  const linked = item('link-skill', { artifactType: 'skill', title: 'tidy', imported: 'https://example.com/s/SKILL.md' });
  const all = [...ITEMS, skill, linked];
  assert.ok(isSkill(skill) && !isSkill(ITEMS[0]!));
  const counts = kindCounts(all).map((c) => [c.kind, c.label, c.count]);
  assert.deepEqual(counts[0], ['all', 'All', 5]);
  assert.deepEqual(counts[counts.length - 1], ['skill', 'Skills', 2]);
  const ids = (kind: 'all' | 'skill') => filterGallery(all, { kind, query: '', sort: 'newest' }).map((i) => i.id);
  assert.ok(!ids('all').includes('report-skill'));
  assert.deepEqual(ids('skill'), ['report-skill', 'link-skill']);
  assert.equal(sourceLabel(skill, CHATS, PROJECTS), 'From the chat Team');
  assert.equal(sourceLabel(linked, CHATS, PROJECTS), 'Imported from https://example.com/s/SKILL.md');
  // Without skills the filter is as before: no Skills choice.
  assert.ok(!kindCounts(ITEMS).some((c) => c.kind === 'skill'));
});

test('the Type select offers All types and each type with its count, and nothing in an empty gallery', () => {
  const options = typeOptions(ITEMS);
  assert.deepEqual(options[0], { value: 'all', label: 'All types', count: ITEMS.length });
  assert.deepEqual(
    options.slice(1).map((o) => o.value),
    kindCounts(ITEMS)
      .slice(1)
      .map((c) => c.kind)
  );
  // An empty gallery has no options: the page hides the select rather than draw it empty.
  assert.deepEqual(typeOptions([]), []);
  const page = readFileSync(join(cwd(), 'webview/pages/app/canvas/gallery.ts'), 'utf8');
  assert.match(page, /this\.typeSelect\.hidden = !types\.length;/);
});

const ids = (list: GalleryItem[]) => list.map((i) => i.id);

test('filtering by type keeps only that type, newest first', () => {
  assert.deepEqual(ids(filterGallery(ITEMS, { kind: 'slides', query: '', sort: 'newest' })), ['deck']);
  assert.deepEqual(ids(filterGallery(ITEMS, { kind: 'document', query: '', sort: 'newest' })), ['notes', 'budget', 'letter']);
});

test('sorting by date, newest or oldest first', () => {
  assert.deepEqual(ids(filterGallery(ITEMS, { kind: 'all', query: '', sort: 'newest' })), ['deck', 'notes', 'budget', 'letter', 'fox']);
  assert.deepEqual(ids(filterGallery(ITEMS, { kind: 'all', query: '', sort: 'oldest' })), ['fox', 'letter', 'budget', 'notes', 'deck']);
});

test('search needs every word, in title, excerpt or source, ignoring case and accents', () => {
  const sourceOf = (i: GalleryItem) => sourceLabel(i, CHATS, PROJECTS);
  const find = (query: string) => ids(filterGallery(ITEMS, { kind: 'all', query, sort: 'newest', sourceOf }));
  assert.deepEqual(find('ORCAMENTO loja'), ['budget']);
  assert.deepEqual(find('loja'), ['notes', 'budget']);
  assert.deepEqual(find('monday'), ['deck']);
  assert.deepEqual(find('renovation'), ['budget', 'fox']);
  assert.deepEqual(find('salarios'), ['budget']);
  assert.deepEqual(find('nothing-like-this'), []);
  assert.deepEqual(find('   ').length, ITEMS.length);
});

test('the source names the chat, its project, or a deleted chat', () => {
  const at = (id: string) => sourceLabel(ITEMS.find((i) => i.id === id)!, CHATS, PROJECTS);
  assert.equal(at('budget'), 'From the chat Shop plans, in Renovation');
  assert.equal(at('deck'), 'From the chat Team');
  assert.equal(at('letter'), 'From a deleted chat');
  assert.equal(at('notes'), '');
  assert.equal(sourceLabel(item('x', { projectId: 'p1' }), CHATS, PROJECTS), 'From the project Renovation');
  assert.equal(sourceLabel(item('x', { imported: 'budget.xlsx' }), CHATS, PROJECTS), 'Imported from budget.xlsx');
});

test('the Create menu has five types in simple mode and more with advanced options', () => {
  assert.deepEqual(
    createTypes(false).map((t) => t.label),
    ['Document', 'Presentation', 'Sheet', 'App', 'Image']
  );
  assert.deepEqual(
    createTypes(true).map((t) => t.label),
    ['Document', 'Presentation', 'Sheet', 'App', 'Image', 'Diagram', 'Code']
  );
  for (const t of createTypes(true)) {
    assert.equal(t.mode, t.type === 'image' ? 'image' : 'canvas', t.label);
    assert.ok(t.starter.endsWith(' '), `${t.label}: the sentence is for the user to finish`);
  }
});

test('the delete question is one whole sentence for one and for several versions', () => {
  assert.equal(deleteQuestion('Draft letter', 1), 'Delete “Draft letter”? It is removed from this computer. The chat it came from stays.');
  assert.equal(deleteQuestion('Draft letter', 2), 'Delete “Draft letter” and its 2 versions? They are removed from this computer. The chat it came from stays.');
  // An imported file or a template came from no chat.
  assert.equal(deleteQuestion('Budget', 1, false), 'Delete “Budget”? It is removed from this computer.');
  assert.equal(deleteQuestion('Budget', 3, false), 'Delete “Budget” and its 3 versions? They are removed from this computer.');
  assert.equal(shownCount(1), '1 artifact');
  assert.equal(shownCount(3), '3 artifacts');
});

test('the delete dialog says a plain-text copy stays (R4.6)', () => {
  const kept = item('plan', { title: 'Plan', chatId: 'c1', copied: true });
  assert.deepEqual(deleteBody(kept), [deleteQuestion('Plan', 1), 'Its plain-text copy in the project’s folder stays. Delete it there if you no longer want it.']);
  assert.deepEqual(deleteBody({ ...kept, copied: false }), [deleteQuestion('Plan', 1)]);
});

/** A code task's origin, active unless `title` is null (the task is gone). */
function task(id: string, title: string | null, repoId: string | null, repoName: string | null): TaskOrigin {
  return { id, title, repoId, repoName, chatId: title ? `chat-${id}` : null, worktree: title ? `/w/${id}` : null, copyable: title !== null };
}

const TASK_ITEMS: GalleryItem[] = [
  item('diagram', { artifactType: 'diagram', title: 'Architecture', chatId: 'ta', task: task('a', 'Login refactor', 'r1', 'shop-api') }),
  item('review', { title: 'Review notes', chatId: 'tb', task: task('b', 'Fix the footer', 'r1', 'shop-api') }),
  item('old', { title: 'Old plan', chatId: 'tc', task: task('c', null, 'r2', 'web') }),
  item('plain', { title: 'Plain notes', chatId: 'c1' }),
];

test('a code task artifact says its task and repository', () => {
  assert.equal(sourceLabel(TASK_ITEMS[0]!, CHATS, PROJECTS), 'Task Login refactor · shop-api');
  assert.equal(sourceLabel(TASK_ITEMS[2]!, CHATS, PROJECTS), 'From a deleted task · web');
  assert.equal(sourceLabel(item('x', { task: task('d', null, 'r9', null) }), CHATS, PROJECTS), 'From a deleted task');
  assert.equal(sourceLabel(item('y', { task: task('e', 'Spike', null, null) }), CHATS, PROJECTS), 'Task Spike');
  assert.equal(sourceLabel(TASK_ITEMS[3]!, CHATS, PROJECTS), 'From the chat Shop plans, in Renovation', 'a plain chat as before');
});

test('the origin filter lists repositories and their tasks, by name', () => {
  assert.deepEqual(originChoices(TASK_ITEMS), [
    {
      value: 'repo:r1',
      name: 'shop-api',
      tasks: [
        { value: 'task:b', name: 'Fix the footer' },
        { value: 'task:a', name: 'Login refactor' },
      ],
    },
    { value: 'repo:r2', name: 'web', tasks: [{ value: 'task:c', name: 'Deleted task' }] },
  ]);
  assert.deepEqual(originChoices(ITEMS), [], 'no task artifacts, no filter');
});

test('the gallery filters by task and by repository', () => {
  const ids = (origin: 'all' | `repo:${string}` | `task:${string}`, kind: 'all' | 'diagram' = 'all') => filterGallery(TASK_ITEMS, { kind, query: '', sort: 'newest', origin }).map((i) => i.id);
  assert.deepEqual(ids('task:a'), ['diagram']);
  assert.deepEqual(ids('repo:r1').sort(), ['diagram', 'review']);
  assert.deepEqual(ids('repo:r2'), ['old']);
  assert.equal(ids('all').length, 4);
  assert.deepEqual(ids('repo:r1', 'diagram'), ['diagram'], 'with the type filter');
  const found = filterGallery(TASK_ITEMS, { kind: 'all', query: 'shop-api', sort: 'newest', sourceOf: (i) => sourceLabel(i, CHATS, PROJECTS) }).map((i) => i.id);
  assert.deepEqual(found.sort(), ['diagram', 'review'], 'the task and repository are searched');
});

test('each type draws its own kind of miniature', () => {
  const text = { text: 'x', snapshot: false };
  assert.equal(previewKind('document', text), 'page');
  assert.equal(previewKind('slides', text), 'slide');
  assert.equal(previewKind('diagram', text), 'diagram');
  assert.equal(previewKind('sheet', text), 'grid');
  assert.equal(previewKind('code', text), 'code');
  assert.equal(previewKind('image', null), 'image', 'an image is served as itself');
  assert.equal(previewKind('app', { text: null, snapshot: true }), 'snapshot');
  assert.equal(previewKind('app', { text: null, snapshot: false }), 'placeholder', 'a page its script builds');
  assert.equal(previewKind('app', null), 'placeholder');
  // Nothing to draw from, or a type with no renderer yet: the type's icon.
  assert.equal(previewKind('document', null), 'icon');
  assert.equal(previewKind('document', { text: '  ', snapshot: false }), 'icon');
  assert.equal(previewKind('whiteboard', text), 'icon');
  assert.equal(previewKind('audio', null), 'icon');
  assert.deepEqual(
    GALLERY_KINDS.filter((k) => needsSource(k.type)).map((k) => k.type),
    ['document', 'slides', 'sheet', 'app', 'diagram', 'code']
  );
});

test('a miniature is drawn again for a new version or the other theme', () => {
  assert.equal(previewKey({ id: 'a', versions: 2 }, 'dark'), 'a:2:dark');
  assert.notEqual(previewKey({ id: 'a', versions: 3 }, 'dark'), previewKey({ id: 'a', versions: 2 }, 'dark'));
  assert.notEqual(previewKey({ id: 'a', versions: 2 }, 'light'), previewKey({ id: 'a', versions: 2 }, 'dark'));
});

test('a miniature shows the start of a page, sheet or code', () => {
  assert.equal(pageBody('# Store budget\n\nRent 800', 'Store budget'), 'Rent 800', 'the title is not repeated');
  assert.equal(pageBody('# Other\n\nRent', 'Store budget'), '# Other\n\nRent');
  const rows = Array.from({ length: 20 }, (_, r) => Array.from({ length: 10 }, (_, c) => `${r}.${c}`));
  const grid = gridOf(rows);
  assert.equal(grid.length, 8);
  assert.equal(grid[0]!.length, 6);
  assert.equal(gridOf([['a very long cell that goes on and on']])[0]![0], 'a very long cell that g…');
  assert.equal(codeLines(Array.from({ length: 40 }, (_, i) => `line ${i}`).join('\n')).split('\n').length, 18);
});

test('the time line says opened or edited, whichever was later', () => {
  const now = new Date(2026, 11, 16, 15, 0);
  const at = (d: Date) => d.toISOString();
  const hoursAgo = (h: number) => at(new Date(now.getTime() - h * 3_600_000));
  const old = at(new Date(2026, 11, 1, 9, 0));
  assert.equal(timeLine({ modified: old, opened: hoursAgo(2) }, now), 'Opened 2 h ago');
  assert.equal(timeLine({ modified: hoursAgo(2), opened: old }, now), 'Edited 2 h ago');
  assert.equal(timeLine({ modified: hoursAgo(2), opened: null }, now), 'Edited 2 h ago');
  assert.equal(timeLine({ modified: at(new Date(now.getTime() - 20_000)), opened: null }, now), 'Edited just now');
  assert.equal(timeLine({ modified: old, opened: at(new Date(now.getTime() - 5 * 60_000)) }, now), 'Opened 5 min ago');
  assert.equal(timeLine({ modified: at(new Date(2026, 11, 15, 9, 0)), opened: null }, now), 'Edited yesterday');
  assert.equal(timeLine({ modified: old, opened: at(new Date(2026, 11, 15, 22, 0)) }, now), 'Opened 17 h ago', 'under 24 h reads in hours');
  assert.equal(timeLine({ modified: old, opened: at(new Date(2026, 11, 13, 9, 0)) }, now), 'Opened 3 days ago');
  assert.equal(timeLine({ modified: old, opened: null }, now), 'Edited on Dec 1', 'a date, without this year');
  assert.equal(timeLine({ modified: at(new Date(2025, 2, 4, 9, 0)), opened: null }, now), 'Edited on Mar 4, 2025', 'with an earlier year');
  assert.equal(timeLine({ modified: hoursAgo(1), opened: hoursAgo(1) }, now), 'Edited 1 h ago', 'a tie reads Edited');
});

test('the grid or list view is remembered', () => {
  const store = new Map<string, string>();
  const g = globalThis as { localStorage?: unknown };
  const before = g.localStorage;
  g.localStorage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) };
  try {
    assert.equal(galleryView.get(), 'grid', 'grid at first');
    galleryView.set('list');
    assert.equal(store.get('cortex.gallery.view'), 'list');
    assert.equal(galleryView.get(), 'list', 'read back, as after leaving and coming back');
    store.set('cortex.gallery.view', 'tiles');
    assert.equal(galleryView.get(), 'grid', 'anything else reads as grid');
  } finally {
    g.localStorage = before;
  }
});

test('no script of an artifact runs in a miniature', () => {
  const read = (file: string) => readFileSync(join(cwd(), 'webview/pages/app', file), 'utf8');
  const previews = read('canvas/gallery-previews.ts');
  // An app's snapshot: its own no-script address, in a frame sandboxed without scripts.
  assert.match(previews, /h\('iframe', \{ class: 'thumb-app', sandbox: '',/);
  assert.match(previews, /appUrl\(`snapshot\/\$\{item\.id\}`/);
  assert.ok(!/sandbox: '[^']*allow-scripts/.test(previews), 'no miniature frame may run scripts');
  // A document goes through the inert renderer only, never the chat's (whose hooks draw frames).
  assert.ok(previews.includes('inertMarkdown(') && !/\bmarkdown\(/.test(previews));
  const markdown = read('ui/markdown.ts');
  const inert = markdown.slice(markdown.indexOf('const INERT_TAGS'));
  for (const tag of ['img', 'iframe', 'video', 'audio', 'svg', 'object', 'embed', 'link']) assert.ok(inert.includes(`'${tag}'`), `${tag} is left out of a miniature`);
  assert.ok(!inert.includes('markdownHooks'), 'no hook runs on a miniature');
  // Diagrams and slides are drawn in the offline frame and shown as SVG images.
  assert.match(previews, /data:image\/svg\+xml/);
});

/** R6.8: a run's report says which agent made it, and the Origin filter finds an agent's runs. */
const run = (agentId: string, agentName: string) => ({ agentId, agentName, runId: `r-${agentId}`, taskId: 't1', trigger: 'manual' as const, startedAt: '2026-12-17T09:00:00Z', endedAt: '2026-12-17T09:00:41Z' });
const RUN_ITEMS: GalleryItem[] = [
  item('news', { title: 'Morning news', chatId: 'c-run', agentRun: run('noticias', 'Notícias') }),
  item('mail', { title: 'Inbox digest', chatId: 'c-run2', agentRun: run('gone', 'Correio') }),
  item('plain', { title: 'Plain', chatId: 'c1' }),
];

test('a run’s artifact says which agent made it, by its current name', () => {
  const agents = [{ id: 'noticias', name: 'News desk' }];
  assert.equal(sourceLabel(RUN_ITEMS[0]!, CHATS, PROJECTS, agents), 'From a run of the agent News desk');
  // A deleted agent keeps the name it had when it ran.
  assert.equal(sourceLabel(RUN_ITEMS[1]!, CHATS, PROJECTS, agents), 'From a run of the agent Correio');
  assert.equal(sourceLabel(RUN_ITEMS[2]!, CHATS, PROJECTS, agents), 'From the chat Shop plans, in Renovation');
});

test('the Origin filter finds every agent run, or one agent’s', () => {
  assert.deepEqual(agentChoices(RUN_ITEMS), [
    { value: 'agent:gone', name: 'Correio' },
    { value: 'agent:noticias', name: 'Notícias' },
  ]);
  assert.deepEqual(agentChoices(ITEMS), []);
  const ids = (origin: 'agents' | `agent:${string}`) => filterGallery(RUN_ITEMS, { kind: 'all', query: '', sort: 'newest', origin }).map((i) => i.id);
  assert.deepEqual(ids('agents').sort(), ['mail', 'news']);
  assert.deepEqual(ids('agent:noticias'), ['news']);
  assert.deepEqual(ids('agent:nobody'), []);
});

test('the agent page’s Results opens the gallery once on that agent', () => {
  assert.equal(takeWantedOrigin(), null);
  wantOrigin('agent:noticias');
  assert.equal(takeWantedOrigin(), 'agent:noticias');
  assert.equal(takeWantedOrigin(), null);
});
