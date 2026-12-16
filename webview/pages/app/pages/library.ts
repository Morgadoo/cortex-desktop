/**
 * The Library page (Biblioteca, roadmap R2.10): every kind of knowledge outside a project on one
 * page, with counts, a search across kinds, an All tab of cards that say how to add each kind, the
 * Artefactos slot (Resources and Apps until R2.12's gallery) and Sources reserved for the Hub. Which
 * tabs show and what search finds are decided in `core/library.ts`; each kind's tab mounts that
 * kind's own page.
 */
import { api } from '../core/api';
import { invoke } from '../core/call';
import { ARTIFACT_SECTIONS, countsOf, groupBySection, isReserved, libraryKey, openLibrary, searchLibrary, sectionDef, visibleTabs, type LibraryCounts, type LibraryItem, type LibrarySection, type LibraryTab } from '../core/library';
import { showAdvanced } from '../core/prefs';
import { state } from '../core/state';
import { ResourcesPage, type Output } from '../canvas/outputs';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { button, emptyState, pageHeader } from '../ui/ui';
import { AppsPage } from './apps';
import { hasInstructions, instructionsPanel, openInstructions, toneLabel } from './instructions';
import { KnowledgePage, knowledgeApi, newKnowledgePage } from './knowledge';
import { createLibrary, LibrariesPage, listLibraries } from './libraries';
import { editSkill, SkillsPage } from './skills';
import { editWorkflow, WorkflowsPage, workflowsApi } from './workflows';

/** What a mounted section is: one of the kinds' pages, or the instructions panel. */
interface Section {
  el: HTMLElement;
  update?(): void;
  dispose?(): void;
}

/** Everything the Library holds, as search and counts see it. A store that fails counts as empty. */
async function loadItems(): Promise<LibraryItem[]> {
  const safe = <T>(p: Promise<T[]>) => p.catch((): T[] => []);
  const [memories, pages, libraries, skills, workflows, outputs, apps] = await Promise.all([
    api
      .memories()
      .then((m) => m.items)
      .catch(() => []),
    safe(knowledgeApi.pages()),
    safe(listLibraries()),
    safe(api.skills()),
    safe(workflowsApi.list()),
    safe(invoke<Output[]>('chat_outputs', { conversationId: null })),
    safe(invoke<{ id: string; title: string }[]>('chat_list_apps')),
  ]);
  const i = state.instructions;
  const custom = i.custom.trim();
  return [
    ...memories.map((m): LibraryItem => ({ section: 'memories', id: m.id, title: m.text, detail: m.category })),
    ...pages.map((p): LibraryItem => ({ section: 'pages', id: p.id, title: p.title, detail: p.body })),
    ...libraries.map((l): LibraryItem => ({ section: 'files', id: l.id, title: l.name, detail: [l.description, ...l.documents.map((d) => d.name)].join(' ') })),
    ...(hasInstructions(i) ? [{ section: 'instructions' as const, id: 'instructions', title: custom.split('\n')[0] || i.name || toneLabel(i.tone), detail: [i.name, toneLabel(i.tone), custom].join(' ') }] : []),
    ...skills.map((s): LibraryItem => ({ section: 'skills', id: s.name, title: s.name, detail: s.description })),
    ...workflows.map((w): LibraryItem => ({ section: 'workflows', id: w.id, title: w.name, detail: [w.description, ...w.steps].join(' ') })),
    ...outputs.map((o): LibraryItem => ({ section: 'resources', id: `${o.conversationId}/${o.id}`, title: o.title, detail: o.kind })),
    ...apps.map((a): LibraryItem => ({ section: 'apps', id: a.id, title: a.title, detail: '' })),
  ];
}

export class LibraryPage {
  readonly el = h('div', { class: 'page library-page' });
  readonly key: string;
  private items: LibraryItem[] = [];
  private counts: LibraryCounts = {};
  private loaded = false;
  private query = '';
  private advanced = showAdvanced.get();
  private tabRow = h('div', { class: 'library-tabs', role: 'tablist', 'aria-label': 'Library' });
  private body = h('div', { class: 'library-body' });
  private section: Section | null = null;

  constructor(private readonly tab: LibraryTab) {
    this.key = libraryKey(tab);
    const search = h('input', { class: 'input', type: 'search', placeholder: 'Search the library', 'aria-label': 'Search the library' });
    search.addEventListener('input', () => {
      this.query = search.value;
      this.renderBody();
    });
    this.el.append(
      pageHeader('Library', 'Everything the assistant knows outside a project: what it remembers, your pages, files and instructions, and the skills it uses.', h('div', { class: 'search-wrap library-search' }, icon('search', 16), search)),
      this.tabRow,
      this.body
    );
    this.renderTabs();
    this.renderBody();
    void this.load();
  }

  /** Loads every kind for the counts and the search, then redraws what depends on them. */
  private async load() {
    this.items = await loadItems();
    this.counts = countsOf(this.items);
    this.loaded = true;
    this.renderTabs();
    if (this.query || this.tab === 'all') this.renderBody();
  }

  private tabs(): LibraryTab[] {
    return visibleTabs({ advanced: this.advanced, counts: this.counts, current: this.tab });
  }

  private renderTabs() {
    const tabs = this.tabs();
    const label = (t: LibraryTab) => (t === 'all' ? 'All' : sectionDef(t).label);
    const buttons = tabs.map((t) => {
      const reserved = t !== 'all' && isReserved(t);
      const active = t === this.tab;
      const count = t !== 'all' && !reserved && this.loaded ? h('span', { class: 'tab-count' }, String(this.counts[t] ?? 0)) : null;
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
          title: reserved ? 'Coming soon' : undefined,
          on: { click: () => !reserved && !active && openLibrary(t) },
        },
        label(t),
        count,
        reserved ? h('span', { class: 'tab-soon' }, 'Coming soon') : null
      );
      // The Artefactos slot and the reserved Sources start after a thin separator.
      const first = t === ARTIFACT_SECTIONS.find((s) => tabs.includes(s)) || reserved;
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

  /** A kind's own page, inside the Library. */
  private mount(section: LibrarySection): Section {
    switch (section) {
      case 'memories':
        return new KnowledgePage('facts');
      case 'pages':
        return new KnowledgePage('pages');
      case 'files':
        return new LibrariesPage();
      case 'instructions':
        return { el: instructionsPanel(() => void this.load()) };
      case 'skills':
        return new SkillsPage();
      case 'workflows':
        return new WorkflowsPage();
      case 'resources':
        return new ResourcesPage();
      case 'apps':
        return new AppsPage();
      case 'sources':
        return { el: this.overview() };
    }
  }

  /** What adds one of a kind, where the app can: the same editors the kinds' pages open. */
  private add(section: LibrarySection): (() => void) | null {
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

  /** All: one card per shown section, with its count, and how to add one when it is empty. */
  private overview(): HTMLElement {
    const sections = this.tabs().filter((t): t is LibrarySection => t !== 'all');
    return h(
      'div',
      { class: 'library-cards' },
      sections.map((id) => {
        const def = sectionDef(id);
        const reserved = isReserved(id);
        const count = this.counts[id] ?? 0;
        const empty = this.loaded && !reserved && count === 0;
        const add = empty && def.empty.action ? this.add(id) : null;
        return h(
          'section',
          { class: `card library-card${reserved ? ' reserved' : ''}`, 'data-section': id },
          h(
            'button',
            { type: 'button', class: 'library-card-head', disabled: reserved, on: { click: () => openLibrary(id) } },
            h('span', { class: 'library-card-icon' }, icon(def.icon, 18)),
            h('strong', {}, def.label),
            h('span', { class: 'spacer' }),
            reserved ? h('span', { class: 'tab-soon' }, 'Coming soon') : this.loaded ? h('span', { class: 'tab-count' }, String(count)) : null
          ),
          h('p', { class: 'muted' }, def.description),
          empty ? h('p', { class: 'library-card-empty' }, def.empty.body) : null,
          add ? button({ variant: 'secondary', size: 'sm', icon: 'plus', label: def.empty.action as string, onClick: add }) : null
        );
      })
    );
  }

  /** Search: the matching items of the shown sections, grouped by section. */
  private results(): HTMLElement {
    if (!this.loaded) return h('p', { class: 'muted' }, 'Loading…');
    const shown = new Set(this.tabs());
    const found = groupBySection(searchLibrary(this.items, this.query).filter((i) => shown.has(i.section)));
    if (!found.length) return emptyState('search', 'No match', 'Nothing in the library matches.');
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
              { type: 'button', class: 'library-result', on: { click: () => openLibrary(section) } },
              h('span', { class: 'result-title' }, item.title || '—'),
              item.detail ? h('span', { class: 'muted no-translate library-result-detail' }, item.detail.replace(/[#*_`>]/g, '').slice(0, 140)) : null
            )
          )
        );
      })
    );
  }

  update() {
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
