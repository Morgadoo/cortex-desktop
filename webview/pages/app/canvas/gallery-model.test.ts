/**
 * The Artefactos gallery (R2.12): type names, the type filter with counts, search over title,
 * excerpt and source, sort by date, where an artifact came from, the Create menu in simple and
 * advanced mode, and the delete question.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { createTypes, deleteQuestion, filterGallery, GALLERY_KINDS, kindCounts, kindLabel, originChoices, shownCount, sourceLabel, type GalleryItem } from './gallery-model';
import type { TaskOrigin } from '../core/generated/ipc';
import { kindOf } from './artifact-model';

function item(id: string, over: Partial<GalleryItem> = {}): GalleryItem {
  return {
    id,
    artifactType: 'document',
    title: id,
    chatId: null,
    projectId: null,
    created: '2026-12-01T10:00:00Z',
    modified: '2026-12-01T10:00:00Z',
    versions: 1,
    bytes: 10,
    excerpt: '',
    task: null,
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
  assert.equal(shownCount(1), '1 artifact');
  assert.equal(shownCount(3), '3 artifacts');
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
