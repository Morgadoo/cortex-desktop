/**
 * The Artefactos gallery (R2.12, report 09 §9.2) as plain data: how each artifact type is named
 * and drawn, the type filter with its counts, search, sort by date, where an artifact came from
 * (a chat, a project, or a code task and its repository, R3.11), the filter by repository or
 * task, the Create menu's types in simple and advanced mode, and the delete question. No DOM here, so
 * the rules are unit-tested; `gallery.ts` draws what this module says.
 */
import type { ArtifactType, GalleryItem, TaskOrigin } from '../core/generated/ipc';
import { plural } from '../core/plural';

export type { GalleryItem };

interface KindDef {
  type: ArtifactType;
  label: string;
  /** The filter chip's label. */
  many: string;
  icon: string;
}

/** The user types, in the gallery's order; the first seven are what the store holds today. */
export const GALLERY_KINDS: readonly KindDef[] = [
  { type: 'document', label: 'Document', many: 'Documents', icon: 'file' },
  { type: 'slides', label: 'Presentation', many: 'Presentations', icon: 'monitor' },
  { type: 'sheet', label: 'Sheet', many: 'Sheets', icon: 'table' },
  { type: 'app', label: 'App', many: 'Apps', icon: 'apps' },
  { type: 'image', label: 'Image', many: 'Images', icon: 'image' },
  { type: 'diagram', label: 'Diagram', many: 'Diagrams', icon: 'branch' },
  { type: 'code', label: 'Code', many: 'Code', icon: 'code' },
  { type: 'whiteboard', label: 'Whiteboard', many: 'Whiteboards', icon: 'edit' },
  { type: 'data', label: 'Data', many: 'Data', icon: 'table' },
  { type: 'model3d', label: '3D model', many: '3D models', icon: 'grid' },
  { type: 'page', label: 'Page', many: 'Pages', icon: 'globe' },
  { type: 'audio', label: 'Audio', many: 'Audio', icon: 'speaker' },
  { type: 'video', label: 'Video', many: 'Videos', icon: 'video' },
  { type: 'notebook', label: 'Notebook', many: 'Notebooks', icon: 'book' },
  { type: 'form', label: 'Form', many: 'Forms', icon: 'checklist' },
];

const OTHER: KindDef = { type: 'document', label: 'Artifact', many: 'Artifacts', icon: 'file' };

export function kindDef(type: ArtifactType): KindDef {
  return GALLERY_KINDS.find((k) => k.type === type) ?? { ...OTHER, type };
}

/** The type's name on a card: "Document". */
export function kindLabel(type: ArtifactType): string {
  return kindDef(type).label;
}

export type KindFilter = 'all' | ArtifactType;

/** The filter chips: All, then each type the user has, in the gallery's order, with counts. */
export function kindCounts(items: readonly GalleryItem[]): { kind: KindFilter; label: string; icon: string; count: number }[] {
  const present = GALLERY_KINDS.filter((k) => items.some((i) => i.artifactType === k.type));
  const extra = [...new Set(items.map((i) => i.artifactType))].filter((t) => !GALLERY_KINDS.some((k) => k.type === t)).map(kindDef);
  return [
    { kind: 'all' as KindFilter, label: 'All', icon: 'grid', count: items.length },
    ...[...present, ...extra].map((k) => ({ kind: k.type as KindFilter, label: k.many, icon: k.icon, count: items.filter((i) => i.artifactType === k.type).length })),
  ];
}

/** A chat as the gallery needs it to say where an artifact came from. */
export interface ChatRef {
  id: string;
  title: string;
  projectId?: string | null;
}

export interface ProjectRef {
  id: string;
  name: string;
}

/** Where a code task's artifact came from: "Task Login refactor · shop-api". */
export function taskLabel(task: TaskOrigin): string {
  if (task.title === null) return task.repoName ? `From a deleted task · ${task.repoName}` : 'From a deleted task';
  return task.repoName ? `Task ${task.title} · ${task.repoName}` : `Task ${task.title}`;
}

/** Where an artifact came from, as a whole sentence: "From the chat Shop plans, in Renovation". */
export function sourceLabel(item: GalleryItem, chats: readonly ChatRef[], projects: readonly ProjectRef[]): string {
  if (item.task) return taskLabel(item.task);
  if (!item.chatId) {
    const project = projects.find((p) => p.id === item.projectId);
    return project ? `From the project ${project.name}` : '';
  }
  const chat = chats.find((c) => c.id === item.chatId);
  if (!chat) return 'From a deleted chat';
  const project = projects.find((p) => p.id === (item.projectId ?? chat.projectId));
  const title = chat.title || 'Untitled chat';
  return project ? `From the chat ${title}, in ${project.name}` : `From the chat ${title}`;
}

export type GallerySort = 'newest' | 'oldest';

/** The Origin filter's value: every artifact, a repository's (`repo:<id>`) or a task's (`task:<id>`). */
export type OriginFilter = 'all' | `repo:${string}` | `task:${string}`;

/** A repository in the Origin filter, with its tasks that made artifacts. */
export interface OriginChoice {
  value: OriginFilter;
  name: string;
  tasks: { value: OriginFilter; name: string }[];
}

/** The repositories and tasks the artifacts came from, by name; empty when none came from a task. */
export function originChoices(items: readonly GalleryItem[]): OriginChoice[] {
  const repos = new Map<string, OriginChoice>();
  for (const { task } of items) {
    if (!task) continue;
    const key = task.repoId ?? '';
    let repo = repos.get(key);
    if (!repo) {
      repo = { value: `repo:${key}`, name: task.repoName ?? 'Removed repository', tasks: [] };
      repos.set(key, repo);
    }
    if (!repo.tasks.some((t) => t.value === `task:${task.id}`)) repo.tasks.push({ value: `task:${task.id}`, name: task.title ?? 'Deleted task' });
  }
  const byName = (a: { name: string }, b: { name: string }) => a.name.localeCompare(b.name);
  return [...repos.values()].sort(byName).map((r) => ({ ...r, tasks: r.tasks.sort(byName) }));
}

/** Whether `item` came from the repository or task `origin` names. */
function fromOrigin(item: GalleryItem, origin: OriginFilter): boolean {
  if (origin === 'all') return true;
  if (!item.task) return false;
  return origin.startsWith('task:') ? origin === `task:${item.task.id}` : origin === `repo:${item.task.repoId ?? ''}`;
}

/** Lower case without accents, so "orçamento" is found by "orcamento" (as the Library's search). */
function fold(text: string): string {
  return text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
}

/**
 * The artifacts shown: of the chosen type and origin, holding every word of the query in their
 * title, excerpt or source (`sourceOf`), sorted by their last change; ties by title.
 */
export function filterGallery(items: readonly GalleryItem[], c: { kind: KindFilter; query: string; sort: GallerySort; origin?: OriginFilter; sourceOf?: (item: GalleryItem) => string }): GalleryItem[] {
  const words = fold(c.query).split(/\s+/).filter(Boolean);
  const time = (i: GalleryItem) => Date.parse(i.modified) || 0;
  return items
    .filter((i) => c.kind === 'all' || i.artifactType === c.kind)
    .filter((i) => fromOrigin(i, c.origin ?? 'all'))
    .filter((i) => {
      if (!words.length) return true;
      const text = fold([i.title, i.excerpt, c.sourceOf?.(i) ?? ''].join(' '));
      return words.every((w) => text.includes(w));
    })
    .sort((a, b) => (c.sort === 'newest' ? time(b) - time(a) : time(a) - time(b)) || a.title.localeCompare(b.title));
}

/** A type the Create menu offers, the composer option it turns on, and the sentence it starts with. */
export interface CreateType {
  type: ArtifactType;
  label: string;
  icon: string;
  mode: 'canvas' | 'image';
  starter: string;
}

const CREATE: readonly (CreateType & { advanced: boolean })[] = [
  { type: 'document', label: 'Document', icon: 'file', mode: 'canvas', starter: 'Write a document about ', advanced: false },
  { type: 'slides', label: 'Presentation', icon: 'monitor', mode: 'canvas', starter: 'Make a presentation about ', advanced: false },
  { type: 'sheet', label: 'Sheet', icon: 'table', mode: 'canvas', starter: 'Make a sheet with ', advanced: false },
  { type: 'app', label: 'App', icon: 'apps', mode: 'canvas', starter: 'Build an app that ', advanced: false },
  { type: 'image', label: 'Image', icon: 'image', mode: 'image', starter: 'An image of ', advanced: false },
  { type: 'diagram', label: 'Diagram', icon: 'branch', mode: 'canvas', starter: 'Draw a diagram of ', advanced: true },
  { type: 'code', label: 'Code', icon: 'code', mode: 'canvas', starter: 'Write code that ', advanced: true },
];

/** The Create menu (report 09 §9.5): five types in simple mode, more with advanced options. */
export function createTypes(advanced: boolean): CreateType[] {
  return CREATE.filter((t) => advanced || !t.advanced).map(({ advanced: _, ...t }) => t);
}

/** The confirmation before deleting, as one whole sentence for one version and for several. */
export function deleteQuestion(title: string, versions: number): string {
  return plural(
    versions,
    {
      one: 'Delete “{1}”? It is removed from this computer. The chat it came from stays.',
      other: 'Delete “{1}” and its {0} versions? They are removed from this computer. The chat it came from stays.',
    },
    title || 'Untitled'
  );
}

/** How many artifacts are shown, as a whole sentence. */
export function shownCount(n: number): string {
  return plural(n, { one: '{0} artifact', other: '{0} artifacts' });
}
