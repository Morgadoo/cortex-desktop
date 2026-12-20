/**
 * The Library page (Biblioteca, roadmap R2.10): every kind of knowledge outside a project on one
 * page, with counts, a search across kinds, an All tab of cards that say how to add each kind, the
 * Artefactos gallery (R2.12, `canvas/gallery.ts`) and Sources reserved for the Hub. A scope
 * control (R4.8) narrows it to one project's knowledge. Which tabs show, what search finds and what
 * belongs to a project are decided in `core/library.ts`; each kind's tab mounts that kind's own page.
 */
import { api } from '../core/api';
import { invoke } from '../core/call';
import {
  startsGroup,
  artifactProject,
  countsOf,
  groupBySection,
  hasProjectScope,
  isReserved,
  libraryKey,
  libraryView,
  memoryProject,
  openLibrary,
  scopeItems,
  searchLibrary,
  sectionDef,
  visibleTabs,
  type LibraryCounts,
  type LibraryItem,
  type LibraryScope,
  type LibrarySection,
  type LibraryTab,
} from '../core/library';
import { showAdvanced } from '../core/prefs';
import { openProject } from '../core/project-page';
import { navigate, state } from '../core/state';
import type { Project } from '../core/api';
import { GalleryPage } from '../canvas/gallery';
import { kindLabel, type GalleryItem } from '../canvas/gallery-model';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { button, emptyState, pageHeader } from '../ui/ui';
import { hasInstructions, instructionsPanel, openInstructions, projectInstructionsPanel, toneLabel } from './instructions';
import { KnowledgePage, knowledgeApi, newKnowledgePage } from './knowledge';
import { createLibrary, LibrariesPage, listLibraries } from './libraries';
import { editSkill, SkillsPage } from './skills';
import { editWorkflow, WorkflowsPage, workflowsApi } from './workflows';
import { skeleton } from '../ui/loader';
import { NotesPage } from './notes';

/** What a mounted section is: one of the kinds' pages, or the instructions panel. */
interface Section {
  el: HTMLElement;
  update?(): void;
  dispose?(): void;
}

/**
 * Everything the Library holds, as search and counts see it, each item tagged with its project.
 * In a project scope the project's instructions are an item too. A store that fails counts as empty.
 */
async function loadItems(scope: LibraryScope): Promise<LibraryItem[]> {
  const safe = <T>(p: Promise<T[]>) => p.catch((): T[] => []);
  const [memories, pages, libraries, skills, workflows, artifacts] = await Promise.all([
    api
      .memories()
      .then((m) => m.items)
      .catch(() => []),
    safe(knowledgeApi.pages()),
    safe(listLibraries()),
    safe(api.skills()),
    safe(workflowsApi.list()),
    safe(invoke<GalleryItem[]>('chat_gallery')),
  ]);
  const i = state.instructions;
  const custom = i.custom.trim();
  const project = state.projects.find((p) => p.id === scope);
  const projectText = project?.instructions.trim() ?? '';
  return [
    ...memories.map((m): LibraryItem => ({ section: 'memories', id: m.id, title: m.text, detail: m.category, project: memoryProject(m.scope) })),
    ...pages.map((p): LibraryItem => ({ section: 'pages', id: p.id, title: p.title, detail: p.body })),
    ...libraries.map((l): LibraryItem => ({ section: 'files', id: l.id, title: l.name, detail: [l.description, ...l.documents.map((d) => d.name)].join(' '), project: state.projects.find((p) => p.libraryId === l.id)?.id ?? null })),
    ...(hasInstructions(i) ? [{ section: 'instructions' as const, id: 'instructions', title: custom.split('\n')[0] || i.name || toneLabel(i.tone), detail: [i.name, toneLabel(i.tone), custom].join(' ') }] : []),
    ...(project && projectText ? [{ section: 'instructions' as const, id: `instructions:${project.id}`, title: projectText.split('\n')[0] ?? '', detail: projectText, project: project.id }] : []),
    ...skills.map((s): LibraryItem => ({ section: 'skills', id: s.name, title: s.name, detail: s.description })),
    ...workflows.map((w): LibraryItem => ({ section: 'workflows', id: w.id, title: w.name, detail: [w.description, ...w.steps].join(' ') })),
    ...artifacts.map((a): LibraryItem => ({ section: 'artifacts', id: a.id, title: a.title, detail: [kindLabel(a.artifactType), a.excerpt].join(' '), project: artifactProject(a, state.conversations) })),
  ];
}

/** What a scoped kind's card in All says when the project has none, and what adds one (R4.8). */
const PROJECT_EMPTY: Partial<Record<LibrarySection, { body: string; action: string | null }>> = {
  memories: { body: 'The assistant saves facts here as you chat in this project. You can also add one yourself.', action: 'Add a memory' },
  files: { body: 'This project has no files yet. Add them on the project page; every chat in the project reads them.', action: 'Add files on the project page' },
  instructions: { body: 'This project has no instructions yet. Write them on the project page.', action: 'Edit on the project page' },
  artifacts: { body: 'Ask for a document, a sheet or an app in one of this project’s chats and it shows here.', action: null },
};

/** What the scope control is drawn from: the projects' ids and names. */
const projectsKey = () => JSON.stringify(state.projects.map((p) => [p.id, p.name]));

export class LibraryPage {
  readonly el = h('div', { class: 'page library-page' });
  readonly key: string;
  /** Every item, tagged with its project: which tabs show in simple mode is decided on these. */
  private all: LibraryItem[] = [];
  /** The items of the scope: the counts and the search. */
  private items: LibraryItem[] = [];
  private counts: LibraryCounts = {};
  private loaded = false;
  private query = '';
  private advanced = showAdvanced.get();
  private tabRow = h('div', { class: 'library-tabs', role: 'tablist', 'aria-label': 'Library' });
  private body = h('div', { class: 'library-body' });
  private scopeSlot = h('div', { class: 'library-scope-slot' });
  /** The projects the scope control was drawn from, so it is redrawn only when they change. */
  private drawnProjects = '';
  private section: Section | null = null;

  constructor(
    private readonly tab: LibraryTab,
    private readonly scope: LibraryScope = 'all'
  ) {
    this.key = libraryKey(tab, scope);
    const search = h('input', { class: 'input', type: 'search', placeholder: 'Search the library', 'aria-label': 'Search the library' });
    search.addEventListener('input', () => {
      this.query = search.value;
      this.renderBody();
    });
    this.el.append(
      pageHeader(
        'Library',
        scope === 'all'
          ? 'Everything the assistant knows outside a project: what it remembers, your pages, files and instructions, and the skills it uses.'
          : 'What the assistant keeps for one project: the facts that apply in it, its files, its instructions and its artifacts.',
        this.scopeSlot,
        h('div', { class: 'search-wrap library-search' }, icon('search', 16), search)
      ),
      this.tabRow,
      this.body
    );
    this.renderScope();
    this.renderTabs();
    this.renderBody();
    void this.load();
  }

  /** The project in scope, or `undefined` for everything (or a project since deleted). */
  private project(): Project | undefined {
    return this.scope === 'all' ? undefined : state.projects.find((p) => p.id === this.scope);
  }

  /** Whether a section's items are counted and listed in this scope. */
  private scoped(section: LibrarySection): boolean {
    return this.scope === 'all' || hasProjectScope(section);
  }

  /** Another tab in the same scope; the scope changes only by the control. */
  private go(tab: LibraryTab) {
    navigate(libraryView(tab, this.scope));
  }

  /** Loads every kind for the counts and the search, then redraws what depends on them. */
  private async load() {
    this.all = await loadItems(this.scope);
    this.items = scopeItems(this.all, this.scope);
    this.counts = countsOf(this.items);
    this.loaded = true;
    this.renderTabs();
    if (this.query || this.tab === 'all') this.renderBody();
  }

  /**
   * The scope control (R4.8): Everything, or a project from the picker. Drawn only once the user
   * has a project (or a project scope is in use), so the Library stays as it was without one.
   */
  private renderScope() {
    const projects = state.projects;
    this.drawnProjects = projectsKey();
    if (!projects.length && this.scope === 'all') {
      clear(this.scopeSlot);
      return;
    }
    const all = this.scope === 'all';
    const everything = h('button', { type: 'button', class: `library-scope-all${all ? ' active' : ''}`, 'aria-pressed': String(all), on: { click: () => !all && openLibrary(this.tab, 'all') } }, 'Everything');
    const pick = h(
      'select',
      { class: `library-scope-project${all ? '' : ' active'}`, 'aria-label': 'Project' },
      h('option', { value: '' }, 'Choose a project…'),
      projects.map((p) => h('option', { value: p.id, class: 'no-translate' }, p.name))
    );
    pick.value = all ? '' : this.scope;
    pick.addEventListener('change', () => {
      if (pick.value && pick.value !== this.scope) openLibrary(this.tab, pick.value);
    });
    clear(this.scopeSlot, h('div', { class: 'library-scope', role: 'group', 'aria-label': 'Filter by project' }, everything, pick));
  }

  private tabs(): LibraryTab[] {
    // Decided on everything, so changing the scope never makes a tab appear or vanish.
    return visibleTabs({ advanced: this.advanced, counts: countsOf(this.all), current: this.tab });
  }

  private renderTabs() {
    const tabs = this.tabs();
    const label = (t: LibraryTab) => (t === 'all' ? 'All' : sectionDef(t).label);
    const buttons = tabs.map((t, i) => {
      const reserved = t !== 'all' && isReserved(t);
      const active = t === this.tab;
      const count = t !== 'all' && t !== 'notes' && !reserved && this.loaded && this.scoped(t) ? h('span', { class: 'tab-count' }, String(this.counts[t] ?? 0)) : null;
      const el = h(
        'button',
        {
          type: 'button',
          role: 'tab',
          class: `tab${active ? ' active' : ''}${reserved ? ' reserved' : ''}`,
          'aria-selected': String(active),
          'aria-disabled': reserved ? 'true' : undefined,
          tabindex: active ? '0' : '-1',
          'data-tab': t,
          title: reserved ? 'Coming soon' : t !== 'all' && !this.scoped(t) ? (sectionDef(t).unscoped ?? undefined) : undefined,
          on: { click: () => !reserved && !active && this.go(t) },
        },
        label(t),
        count,
        reserved ? h('span', { class: 'tab-soon' }, 'Coming soon') : null
      );
      // Each group (about you, your files, what it can do, made in chats) starts after a thin separator.
      const first = startsGroup(tabs, i);
      return first ? [h('span', { class: 'library-tabs-sep', 'aria-hidden': 'true' }), el] : [el];
    });
    clear(this.tabRow, buttons.flat());
  }

  /** ←/→ (and Home/End) move between the enabled tabs, as a tab list does. */
  private onTabKey = (e: KeyboardEvent) => {
    const enabled = [...this.tabRow.querySelectorAll<HTMLButtonElement>('[role=tab]:not([aria-disabled=true])')];
    const at = enabled.indexOf(document.activeElement as HTMLButtonElement);
    if (at < 0) return;
    const next = e.key === 'ArrowRight' ? at + 1 : e.key === 'ArrowLeft' ? at - 1 : e.key === 'Home' ? 0 : e.key === 'End' ? enabled.length - 1 : null;
    if (next === null) return;
    e.preventDefault();
    enabled[(next + enabled.length) % enabled.length]?.focus();
  };

  private renderBody() {
    this.tabRow.onkeydown = this.onTabKey;
    if (this.query.trim()) {
      this.unmount();
      clear(this.body, this.results());
      return;
    }
    if (this.tab === 'all' || isReserved(this.tab)) {
      this.unmount();
      clear(this.body, this.overview());
      return;
    }
    if (!this.section) this.section = this.mount(this.tab);
    clear(this.body, this.section.el);
  }

  private unmount() {
    this.section?.dispose?.();
    this.section = null;
  }

  /** A kind's own page, inside the Library; in a project scope, that project's part of it. */
  private mount(section: LibrarySection): Section {
    const project = this.project();
    if (project) return this.mountProject(section, project);
    switch (section) {
      case 'memories':
        return new KnowledgePage('facts');
      case 'pages':
        return new KnowledgePage('pages');
      case 'files':
        return new LibrariesPage();
      case 'notes':
        return new NotesPage();
      case 'instructions':
        return { el: instructionsPanel(() => void this.load()) };
      case 'skills':
        return new SkillsPage();
      case 'workflows':
        return new WorkflowsPage();
      case 'artifacts':
        return new GalleryPage(() => void this.load());
      case 'sources':
        return { el: this.overview() };
    }
  }

  /** A kind in a project scope: the project's items, or a plain word that the kind has no project scope. */
  private mountProject(section: LibrarySection, project: Project): Section {
    switch (section) {
      case 'memories':
        return new KnowledgePage('facts', project.id);
      case 'files':
        // Only read when the project has a library, so viewing never creates one.
        return project.libraryId
          ? new LibrariesPage(project.libraryId)
          : {
              el: emptyState(
                'library',
                'This project has no files yet',
                'Files added on the project page are read by every chat in the project.',
                button({ variant: 'primary', icon: 'plus', label: 'Add files on the project page', onClick: () => openProject(project.id, 'files') })
              ),
            };
      case 'instructions':
        return { el: projectInstructionsPanel(project) };
      case 'artifacts':
        return new GalleryPage(() => void this.load(), project.id);
      case 'sources':
        return { el: this.overview() };
      default: {
        const def = sectionDef(section);
        return {
          el: emptyState(def.icon, def.label, def.unscoped ?? '', button({ variant: 'secondary', label: 'Show everything', onClick: () => openLibrary(section, 'all') })),
        };
      }
    }
  }

  /** What adds one of a kind, where the app can: the same editors the kinds' pages open. */
  private add(section: LibrarySection): (() => void) | null {
    const project = this.project();
    if (project) {
      switch (section) {
        case 'memories':
          return () => this.go('memories');
        case 'files':
          return () => openProject(project.id, 'files');
        case 'instructions':
          return () => openProject(project.id);
        default:
          return null;
      }
    }
    switch (section) {
      case 'memories':
        return () => openLibrary('memories');
      case 'pages':
        return () => newKnowledgePage(() => openLibrary('pages'));
      case 'files':
        return () => void createLibrary().then((id) => id && openLibrary('files'));
      case 'instructions':
        return () => void openInstructions().then(() => this.load());
      case 'skills':
        return () => void editSkill(null, () => openLibrary('skills'));
      case 'workflows':
        return () => editWorkflow(null, () => openLibrary('workflows'));
      default:
        return null;
    }
  }

  /**
   * All: one card per shown section, with its count, and how to add one when it is empty. In a
   * project scope a kind with no project scope says so in place of a count.
   */
  private overview(): HTMLElement {
    const sections = this.tabs().filter((t): t is LibrarySection => t !== 'all');
    const inProject = this.scope !== 'all';
    return h(
      'div',
      { class: 'library-cards' },
      sections.map((id) => {
        const def = sectionDef(id);
        const reserved = isReserved(id);
        const scoped = this.scoped(id);
        const count = this.counts[id] ?? 0;
        const empty = this.loaded && !reserved && scoped && count === 0 && id !== 'notes';
        const words = inProject ? PROJECT_EMPTY[id] : def.empty;
        const add = empty && words?.action ? this.add(id) : null;
        return h(
          'section',
          { class: `card library-card${reserved ? ' reserved' : ''}${scoped ? '' : ' unscoped'}`, 'data-section': id },
          h(
            'button',
            { type: 'button', class: 'library-card-head', disabled: reserved, on: { click: () => this.go(id) } },
            h('span', { class: 'library-card-icon' }, icon(def.icon, 18)),
            h('strong', {}, def.label),
            h('span', { class: 'spacer' }),
            reserved ? h('span', { class: 'tab-soon' }, 'Coming soon') : this.loaded && scoped && id !== 'notes' ? h('span', { class: 'tab-count' }, String(count)) : null
          ),
          h('p', { class: 'muted' }, def.description),
          !scoped && !reserved && def.unscoped ? h('p', { class: 'library-card-empty' }, def.unscoped) : null,
          empty && words ? h('p', { class: 'library-card-empty' }, words.body) : null,
          add ? button({ variant: 'secondary', size: 'sm', icon: 'plus', label: words?.action as string, onClick: add }) : null
        );
      })
    );
  }

  /** Search: the matching items of the shown sections in the scope, grouped by section. */
  private results(): HTMLElement {
    if (!this.loaded) return skeleton({ lines: 4 });
    const shown = new Set(this.tabs());
    const found = groupBySection(searchLibrary(this.items, this.query).filter((i) => shown.has(i.section)));
    if (!found.length) return emptyState('search', 'No match', this.scope === 'all' ? 'Nothing in the library matches.' : 'Nothing in this project’s part of the library matches.');
    return h(
      'div',
      { class: 'library-results' },
      found.map(([section, items]) => {
        const def = sectionDef(section);
        return h(
          'section',
          { class: 'library-group', 'data-section': section },
          h('h3', { class: 'section-title' }, icon(def.icon, 16), def.label, h('span', { class: 'tab-count' }, String(items.length))),
          items.map((item) =>
            h(
              'button',
              { type: 'button', class: 'library-result', on: { click: () => this.go(section) } },
              h('span', { class: 'result-title' }, item.title || '—'),
              item.detail ? h('span', { class: 'muted no-translate library-result-detail' }, item.detail.replace(/[#*_`>]/g, '').slice(0, 140)) : null
            )
          )
        );
      })
    );
  }

  update() {
    // The project in scope was deleted: show everything, in place of this view.
    if (this.scope !== 'all' && !this.project()) {
      navigate(libraryView(this.tab, 'all'), false);
      return;
    }
    if (projectsKey() !== this.drawnProjects) this.renderScope();
    // Advanced options changed: the tabs (and All's cards) follow.
    const advanced = showAdvanced.get();
    if (advanced !== this.advanced) {
      this.advanced = advanced;
      this.renderTabs();
      if (!this.section) this.renderBody();
    }
    this.section?.update?.();
  }

  dispose() {
    this.unmount();
  }
}
