/**
 * The Artefactos gallery (R2.12, report 09 §9.2) as plain data: how each artifact type is named
 * and drawn, the type filter with its counts, search, sort by date, where an artifact came from
 * (a chat, a project, a code task and its repository, R3.11, or an agent's run, R6.8), the filter
 * by repository, task or agent, the Create row's types in simple and advanced mode, the delete question, and (gallery-previews)
 * what each card's miniature draws, its time line and the remembered grid/list view. No DOM here, so
 * the rules are unit-tested; `gallery.ts` draws what this module says.
 */
import type { AgentRun, ArtifactType, GalleryItem, PreviewSource, TaskOrigin } from '../core/generated/ipc';
import { plural } from '../core/plural';
import { choice } from '../core/prefs';
import { formatWhen, localeOf } from '../core/locale';

export type { GalleryItem, PreviewSource };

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

/**
 * Skills (R8.25): in the store with their origin, but managed in Competências. The gallery lists
 * them only under their own choice of the Type filter, never under All types.
 */
export const SKILL_KIND: KindDef = { type: 'skill', label: 'Skill', many: 'Skills', icon: 'skill' };

export function isSkill(item: { artifactType: ArtifactType }): boolean {
  return item.artifactType === 'skill';
}

export function kindDef(type: ArtifactType): KindDef {
  if (type === 'skill') return SKILL_KIND;
  return GALLERY_KINDS.find((k) => k.type === type) ?? { ...OTHER, type };
}

/** The type's name on a card: "Document". */
export function kindLabel(type: ArtifactType): string {
  return kindDef(type).label;
}

export type KindFilter = 'all' | ArtifactType;

/** The type filter: All (every type but skills), then each type the user has, in the gallery's order, then Skills, with counts. */
export function kindCounts(items: readonly GalleryItem[]): { kind: KindFilter; label: string; icon: string; count: number }[] {
  const made = items.filter((i) => !isSkill(i));
  const present = GALLERY_KINDS.filter((k) => made.some((i) => i.artifactType === k.type));
  const extra = [...new Set(made.map((i) => i.artifactType))].filter((t) => !GALLERY_KINDS.some((k) => k.type === t)).map(kindDef);
  const skills = items.length - made.length ? [SKILL_KIND] : [];
  return [
    { kind: 'all' as KindFilter, label: 'All', icon: 'grid', count: made.length },
    ...[...present, ...extra, ...skills].map((k) => ({ kind: k.type as KindFilter, label: k.many, icon: k.icon, count: items.filter((i) => i.artifactType === k.type).length })),
  ];
}

/**
 * The Type select's options: "All types", then each type the user has, each with its count. None
 * for an empty gallery, which then hides the select (as Origin hides itself with no repository):
 * a select that can only say "All types · 0" filters nothing.
 */
export function typeOptions(items: readonly GalleryItem[]): { value: KindFilter; label: string; count: number }[] {
  if (!items.length) return [];
  return kindCounts(items).map((c) => ({ value: c.kind, label: c.kind === 'all' ? 'All types' : c.label, count: c.count }));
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

/** An agent as the gallery needs it to name the runs an artifact came from. */
export interface AgentRef {
  id: string;
  name: string;
}

/** The agent of a run, by its name now, else the name it had when it ran (it may be gone). */
function runAgentName(run: AgentRun, agents: readonly AgentRef[]): string {
  return agents.find((a) => a.id === run.agentId)?.name || run.agentName;
}

/** Where an artifact came from, as a whole sentence: "From the chat Shop plans, in Renovation", "Imported from budget.xlsx", "From a run of the agent News". */
export function sourceLabel(item: GalleryItem, chats: readonly ChatRef[], projects: readonly ProjectRef[], agents: readonly AgentRef[] = []): string {
  if (item.agentRun) return `From a run of the agent ${runAgentName(item.agentRun, agents)}`;
  if (item.task) return taskLabel(item.task);
  if (!item.chatId) {
    const project = projects.find((p) => p.id === item.projectId);
    if (project) return `From the project ${project.name}`;
    return item.imported ? `Imported from ${item.imported}` : '';
  }
  const chat = chats.find((c) => c.id === item.chatId);
  if (!chat) return 'From a deleted chat';
  const project = projects.find((p) => p.id === (item.projectId ?? chat.projectId));
  const title = chat.title || 'Untitled chat';
  return project ? `From the chat ${title}, in ${project.name}` : `From the chat ${title}`;
}

export type GallerySort = 'newest' | 'oldest';

/**
 * The Origin filter's value: every artifact, a repository's (`repo:<id>`), a task's (`task:<id>`),
 * every agent run's (`agents`) or one agent's runs (`agent:<id>`, R6.8).
 */
export type OriginFilter = 'all' | `repo:${string}` | `task:${string}` | 'agents' | `agent:${string}`;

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

/** The agents whose runs made artifacts, by name; empty when none came from a run. */
export function agentChoices(items: readonly GalleryItem[], agents: readonly AgentRef[] = []): { value: OriginFilter; name: string }[] {
  const out = new Map<string, string>();
  for (const { agentRun } of items) if (agentRun && !out.has(agentRun.agentId)) out.set(agentRun.agentId, runAgentName(agentRun, agents));
  return [...out].map(([id, name]) => ({ value: `agent:${id}` as OriginFilter, name })).sort((a, b) => a.name.localeCompare(b.name));
}

/**
 * The Origin filter the next gallery opens with, set by the agent page's Results (R6.8) and
 * taken once, so a gallery opened another way starts with every origin.
 */
let wanted: OriginFilter | null = null;

export function wantOrigin(origin: OriginFilter) {
  wanted = origin;
}

export function takeWantedOrigin(): OriginFilter | null {
  const origin = wanted;
  wanted = null;
  return origin;
}

/** Whether `item` came from the repository, task or agent `origin` names. */
function fromOrigin(item: GalleryItem, origin: OriginFilter): boolean {
  if (origin === 'all') return true;
  if (origin === 'agents') return !!item.agentRun;
  if (origin.startsWith('agent:')) return origin === `agent:${item.agentRun?.agentId ?? ''}` && !!item.agentRun;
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
    .filter((i) => (c.kind === 'all' ? !isSkill(i) : i.artifactType === c.kind))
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

/** The Create row's "+": a chat with the canvas option on and an empty message box, for anything else. */
export const CREATE_OTHER = { label: 'Something else', icon: 'plus', mode: 'canvas', starter: '' } as const;

/** The Create row (report 09 §9.5): five types in simple mode, more with advanced options. */
export function createTypes(advanced: boolean): CreateType[] {
  return CREATE.filter((t) => advanced || !t.advanced).map(({ advanced: _, ...t }) => t);
}

/** The confirmation before deleting, as one whole sentence for one version and for several. */
export function deleteQuestion(title: string, versions: number, fromChat = true): string {
  // An imported file or a template's artifact came from no chat: the question names none.
  const forms = fromChat
    ? {
        one: 'Delete “{1}”? It is removed from this computer. The chat it came from stays.',
        other: 'Delete “{1}” and its {0} versions? They are removed from this computer. The chat it came from stays.',
      }
    : {
        one: 'Delete “{1}”? It is removed from this computer.',
        other: 'Delete “{1}” and its {0} versions? They are removed from this computer.',
      };
  return plural(versions, forms, title || 'Untitled');
}

/**
 * What the delete dialog says: the question and, when the artifact's project keeps a plain-text
 * copy (R4.6), a second paragraph that the copy stays, since Cortex never deletes files there.
 */
export function deleteBody(item: Pick<GalleryItem, 'title' | 'versions' | 'chatId' | 'copied'>): string[] {
  const question = deleteQuestion(item.title, item.versions, item.chatId !== null);
  return item.copied ? [question, 'Its plain-text copy in the project’s folder stays. Delete it there if you no longer want it.'] : [question];
}

/** How many artifacts are shown, as a whole sentence. */
export function shownCount(n: number): string {
  return plural(n, { one: '{0} artifact', other: '{0} artifacts' });
}

/**
 * What a card's miniature draws (design D1 of gallery-previews): `source` is what
 * `chat_gallery_previews` gave for it, or null when it gave nothing (not asked yet, or unreadable).
 */
export type PreviewKind = 'page' | 'slide' | 'diagram' | 'grid' | 'code' | 'snapshot' | 'placeholder' | 'image' | 'icon';

const TEXT_KINDS: Partial<Record<ArtifactType, PreviewKind>> = { document: 'page', slides: 'slide', diagram: 'diagram', sheet: 'grid', code: 'code' };

export function previewKind(type: ArtifactType, source: Pick<PreviewSource, 'text' | 'snapshot'> | null): PreviewKind {
  if (type === 'image') return 'image';
  if (type === 'app') return source?.snapshot ? 'snapshot' : 'placeholder';
  const kind = TEXT_KINDS[type];
  return kind && source?.text?.trim() ? kind : 'icon';
}

/** Whether a type's miniature needs its source from the store (an image is served as itself). */
export function needsSource(type: ArtifactType): boolean {
  return type === 'app' || type in TEXT_KINDS;
}

/** A sheet's grid in a miniature: the first rows and columns, cells cut short. */
export function gridOf(rows: readonly (readonly string[])[], maxRows = 8, maxCols = 6, maxChars = 24): string[][] {
  return rows.slice(0, maxRows).map((row) => row.slice(0, maxCols).map((cell) => (cell.length > maxChars ? `${cell.slice(0, maxChars - 1)}…` : cell)));
}

/** A document's body for its miniature: without a first heading that repeats the title (the page shows the title itself). */
export function pageBody(text: string, title: string): string {
  const m = text.match(/^\s*#\s+(.+?)\s*#*\s*(?:\n|$)/);
  return m && m[1]!.trim().toLowerCase() === title.trim().toLowerCase() ? text.slice(m[0].length) : text;
}

/** The first lines of code for its miniature. */
export function codeLines(text: string, max = 18): string {
  return text.split('\n').slice(0, max).join('\n');
}

/** The key a miniature is kept under in memory: a new version, or the other theme, draws it again. */
export function previewKey(item: Pick<GalleryItem, 'id' | 'versions'>, theme: string): string {
  return `${item.id}:${item.versions}:${theme}`;
}

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

/**
 * A card's time line (design D7): "Opened 2 h ago" or "Edited yesterday", by whichever came
 * later, the last open or the last version (a tie reads Edited); `lang` dates older ones.
 */
export function timeLine(item: Pick<GalleryItem, 'modified' | 'opened'>, now: Date = new Date(), lang = 'en'): string {
  const edited = Date.parse(item.modified) || 0;
  const opened = item.opened ? Date.parse(item.opened) || 0 : 0;
  const isOpen = opened > edited;
  const at = new Date(isOpen ? opened : edited);
  const ago = Math.max(0, now.getTime() - at.getTime());
  const day = (d: Date) => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate());
  const days = Math.round((day(now) - day(at)) / 86_400_000);
  if (ago < MINUTE) return isOpen ? 'Opened just now' : 'Edited just now';
  if (ago < HOUR) {
    const n = Math.floor(ago / MINUTE);
    return isOpen ? plural(n, { one: 'Opened {0} min ago', other: 'Opened {0} min ago' }) : plural(n, { one: 'Edited {0} min ago', other: 'Edited {0} min ago' });
  }
  if (days <= 0 || ago < 24 * HOUR) {
    const n = Math.floor(ago / HOUR);
    return isOpen ? plural(n, { one: 'Opened {0} h ago', other: 'Opened {0} h ago' }) : plural(n, { one: 'Edited {0} h ago', other: 'Edited {0} h ago' });
  }
  if (days === 1) return isOpen ? 'Opened yesterday' : 'Edited yesterday';
  if (days < 7) return isOpen ? plural(days, { one: 'Opened {0} day ago', other: 'Opened {0} days ago' }) : plural(days, { one: 'Edited {0} day ago', other: 'Edited {0} days ago' });
  const date = formatWhen(at, { day: 'numeric', month: 'short', ...(at.getFullYear() === now.getFullYear() ? {} : { year: 'numeric' }) }, localeOf(lang));
  return isOpen ? `Opened on ${date}` : `Edited on ${date}`;
}

/** The gallery's view, remembered on this computer (a per-device convenience, like a sort order). */
export type GalleryView = 'grid' | 'list';
export const galleryView = choice<GalleryView>('cortex.gallery.view', ['grid', 'list'], 'grid');
