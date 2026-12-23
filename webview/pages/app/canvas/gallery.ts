/**
 * The Artefactos gallery (R2.12, report 09 §9.2): the Library's Artifacts tab, one card per
 * artifact of the store; a filter by type, search and sort, and by repository or code task when
 * some came from one (R3.11); Open (the artifact panel, beside the gallery), Export (the panel's
 * own list), Open its chat, Copy to repository (a task's artifact) and Delete (after a
 * confirmation). It replaces the former Resources and Apps pages.
 *
 * gallery-previews: the "Create something new" row of tiles (in place of the Create menu), the
 * type tabs with search, sort and a remembered Grid/List switch in one row, and cards like a
 * library's: a miniature of the artifact itself (`gallery-previews.ts`), the title and a time
 * line ("Opened 2 h ago"). What it shows is decided in `gallery-model.ts`.
 *
 * office-import-templates (R4.7): two more tiles in that row, From a template (a menu of the
 * built-in templates) and Import a file (the file picker), which make the artifact here and
 * open it in the panel.
 *
 * project-files-artifacts (R4.6): the same gallery, scoped to one project and embedded in the
 * project page's Files tab (no page header, no Create row: a project's artifacts are made in its
 * chats); the delete question says when a plain-text copy of the artifact stays in a folder.
 */
import { savedDataItem } from './app-storage';
import { logInfo } from '../../../shared/logger';
import { call, invoke, reportError } from '../core/call';
import { interfaceLanguage, translate } from '../core/i18n';
import type { Classification } from '../core/generated/ipc';
import { artifactProject } from '../core/library';
import { perfOn } from '../core/perf';
import { showAdvanced } from '../core/prefs';
import { navigate, state } from '../core/state';
import { newChatFor } from '../shell/nav';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, popover, toast } from '../ui/overlay';
import { emptyState, iconButton, pageHeader } from '../ui/ui';
import { exportArtifactMenu, imageUrl, openArtifact } from './artifact-panel';
import {
  CREATE_OTHER,
  createTypes,
  deleteBody,
  filterGallery,
  type GalleryItem,
  isSkill,
  type GallerySort,
  type GalleryView,
  galleryView,
  type KindFilter,
  typeOptions,
  kindDef,
  type OriginFilter,
  agentChoices,
  originChoices,
  takeWantedOrigin,
  shownCount,
  sourceLabel,
  timeLine,
} from './gallery-model';
import { Previews } from './gallery-previews';
import { copyToRepository } from '../chat/deliverables';
import { openChanges } from '../chat/changes';
import { closePanel, openPanelId, setPanelHost } from './side-panel';
import { classificationBadge, classificationItems, classifies, setClassification } from './classification';
import { importOffice, pickOfficeFile } from './office-import';
import { api } from '../core/api';
import type { DataLock } from '../core/generated/ipc';
import { lockedArtifacts } from '../shell/data-locked';
import { editSkill } from '../pages/skills';
import { fromTemplate, TEMPLATES, type TemplateId } from './templates';
import { skeleton } from '../ui/loader';

let describedBy = 0;

/** A name in the interface language, for an option that also holds a count or a group's label. */
const typeName = (label: string) => translate(label) ?? label;

/** Told when the row made an artifact here (a template, an imported file), to open it. */
type Created = (id: string, edit: boolean) => void;

/** Where a gallery is shown: the Library's tab (none of these), or a project's Files tab (R4.6). */
export interface GalleryOptions {
  /** Inside another page: no page header, no Create row, no footnote. */
  embedded?: boolean;
  /** Told the number of artifacts after each load and delete. */
  onCount?: (n: number) => void;
}

/** Creates an artifact from a built-in template, in the interface language; in `project` when one is given. */
async function createFromTemplate(id: TemplateId, created: Created, project: string | null) {
  const made = fromTemplate(id);
  try {
    const newId = await call<string>('chat_create_from_template', { ...made, projectId: project });
    created(newId, made.artifactType === 'document');
  } catch {
    // Already shown.
  }
}

/** Imports a file the person picks; into `project` when one is given. */
async function importFile(created: Created, project: string | null) {
  const file = await pickOfficeFile();
  if (!file) return;
  const done = await importOffice(file, null, project);
  if (done) created(done.id, false);
}

/** The built-in templates, in a menu under the From a template tile. */
function templateMenu(anchor: HTMLElement, created: Created, project: string | null) {
  const close = popover(
    anchor,
    h(
      'div',
      { class: 'menu' },
      TEMPLATES.map((t) =>
        h(
          'button',
          {
            class: 'menu-item',
            on: {
              click: () => {
                close();
                void createFromTemplate(t.id, created, project);
              },
            },
          },
          icon(t.icon, 16),
          h('span', {}, t.label)
        )
      )
    ),
    'below',
    { focus: true }
  );
}

/**
 * The "Create something new" row: a tile per type the Create menu offered, then From a template
 * and Import a file (R4.7), which make the artifact here and tell `created`, then "+" (design D6).
 * `project`: the Library is scoped to that project (R4.8), so a new chat starts in it and a
 * template or an imported file belongs to it.
 */
function createRow(created: Created, project: string | null): HTMLElement {
  const tile = (label: string, ic: string, kind: string, run: (el: HTMLElement) => void) => {
    const el: HTMLButtonElement = h(
      'button',
      { type: 'button', class: `create-tile kind-${kind}`, on: { click: () => run(el) } },
      h('span', { class: 'create-tile-icon', 'aria-hidden': 'true' }, icon(ic, 22)),
      h('span', { class: 'create-tile-label' }, label)
    );
    return el;
  };
  const title = h('h2', { class: 'gallery-create-title', id: `gallery-create-${++describedBy}` }, 'Create something new');
  return h(
    'section',
    { class: 'gallery-create' },
    title,
    h(
      'div',
      { class: 'gallery-create-row', role: 'group', 'aria-labelledby': title.id },
      createTypes(showAdvanced.get()).map((t) => tile(t.label, t.icon, t.type, () => newChatFor(t.starter, t.mode, project))),
      tile('From a template', 'files', 'template', (el) => templateMenu(el, created, project)),
      tile('Import a file', 'upload', 'import', () => void importFile(created, project)),
      tile(CREATE_OTHER.label, CREATE_OTHER.icon, 'other', () => newChatFor(CREATE_OTHER.starter, CREATE_OTHER.mode, project))
    )
  );
}

export class GalleryPage {
  readonly el: HTMLElement;
  readonly key = 'page:gallery';
  private items: GalleryItem[] = [];
  /** Why the artifacts cannot be opened; null when they can. */
  private lock: DataLock | null = null;
  private loaded = false;
  private kind: KindFilter = 'all';
  private query = '';
  private sort: GallerySort = 'newest';
  /** Set by the agent page's Results (R6.8); every origin otherwise. */
  private origin: OriginFilter = takeWantedOrigin() ?? 'all';
  private view: GalleryView = galleryView.get();
  private create = h('div', { class: 'gallery-create-slot' });
  /** By repository, task or agent; drawn only when some artifact came from a code task or an agent's run. */
  private originSelect = h('select', { class: 'input gallery-origin', 'aria-label': 'Origin', hidden: true });
  /** The type filter: only the types the user has, each with its count. */
  private typeSelect = h('select', { class: 'input gallery-kind', 'aria-label': 'Filter by type' });
  private grid = h('div', { class: 'gallery-grid' });
  private count = h('span', { class: 'muted small gallery-count' });
  private panel = h('aside', { class: 'gallery-panel' });
  private previews = new Previews(this.grid);
  private viewButtons: Record<GalleryView, HTMLButtonElement>;

  /**
   * `changed` is told after a delete, so the Library's counts follow. `project`: only the artifacts
   * of that project and its chats (the Library's project scope, R4.8; a project's Files tab, R4.6).
   */
  constructor(
    private readonly changed: () => void = () => {},
    private readonly project: string | null = null,
    private readonly options: GalleryOptions = {}
  ) {
    this.el = h('div', { class: 'gallery' });
    // The Library's tab is a page; in a project's Files tab the gallery is one section of it.
    this.el.classList.add(options.embedded ? 'embedded' : 'page');
    const search = h('input', { class: 'input', type: 'search', placeholder: 'Search artifacts', 'aria-label': 'Search artifacts' });
    search.addEventListener('input', () => {
      this.query = search.value;
      this.render();
    });
    const sort = h('select', { class: 'input gallery-sort', 'aria-label': 'Sort' }, h('option', { value: 'newest' }, 'Newest first'), h('option', { value: 'oldest' }, 'Oldest first'));
    sort.addEventListener('change', () => {
      this.sort = sort.value === 'oldest' ? 'oldest' : 'newest';
      this.render();
    });
    this.typeSelect.addEventListener('change', () => {
      this.kind = this.typeSelect.value as KindFilter;
      this.render();
    });
    this.originSelect.addEventListener('change', () => {
      this.origin = this.originSelect.value as OriginFilter;
      this.render();
    });
    const viewButton = (v: GalleryView, ic: string, title: string) => h('button', { type: 'button', class: 'seg', title, 'aria-pressed': 'false', on: { click: () => this.setView(v) } }, icon(ic, 15));
    this.viewButtons = { grid: viewButton('grid', 'grid', 'Grid view'), list: viewButton('list', 'list', 'List view') };
    this.el.append(
      h(
        'div',
        { class: 'gallery-main' },
        options.embedded ? null : pageHeader('Artifacts', 'What you made with the assistant: documents, presentations, sheets, apps and images. Open, export or delete them here.'),
        options.embedded ? null : this.create,
        h(
          'div',
          { class: 'gallery-controls', hidden: true },
          this.typeSelect,
          this.originSelect,
          sort,
          h('span', { class: 'spacer' }),
          h('div', { class: 'search-wrap gallery-search' }, icon('search', 15), search),
          h('div', { class: 'segmented gallery-views', role: 'group', 'aria-label': 'View' }, this.viewButtons.grid, this.viewButtons.list)
        ),
        this.count,
        this.grid,
        options.embedded ? null : h('p', { class: 'muted small gallery-note' }, 'Files your chats saved, such as code results, are in each chat’s Outputs panel.')
      ),
      this.panel
    );
    // Artifacts open in the panel beside the gallery, as beside a chat.
    setPanelHost((content) => {
      clear(this.panel, content);
      this.el.classList.toggle('with-panel', content !== null);
    });
    this.renderCreate();
    this.render();
    void this.load();
  }

  /** A template or an imported file made an artifact: list it and open it beside the gallery. */
  private created: Created = (id, edit) => {
    void this.load().then(async () => {
      this.changed();
      if (!(await openArtifact(id, { edit }))) toast('This artifact could not be opened.', 'error');
    });
  };

  /** Reads the artifacts again: after a change made outside the gallery (a plain-text copy turned on). */
  reload(): Promise<void> {
    return this.load();
  }

  private async load() {
    try {
      // Skills come along for the Type filter's Skills choice (R8.25); a project's tab has none.
      const items = await invoke<GalleryItem[]>('chat_gallery', { skills: !this.project });
      this.items = this.project ? items.filter((i) => artifactProject(i, state.conversations) === this.project) : items;
      this.lock = this.made() ? null : await api.dataLock();
    } catch (e) {
      reportError(e);
    }
    this.create.hidden = !!this.lock;
    this.loaded = true;
    this.options.onCount?.(this.made());
    this.render();
  }

  private async unlock() {
    try {
      await api.retryStorage();
    } catch {
      // The page says why, below.
    }
    await this.load();
    if (this.lock) toast('Still locked.', 'error');
    else this.changed();
  }

  private empty(): HTMLElement {
    if (this.lock) return lockedArtifacts(this.lock, () => void this.unlock());
    return this.project
      ? emptyState('grid', 'No artifacts in this project yet', 'Ask for a document, a sheet or an app in one of this project’s chats and it shows here.')
      : emptyState('grid', 'No artifacts yet', 'You have no artifacts yet. Ask for a document, a sheet or an app in a chat and it shows here.');
  }

  /** How many artifacts the person made: skills are not counted. */
  private made(): number {
    return this.items.filter((i) => !isSkill(i)).length;
  }

  private sourceOf = (item: GalleryItem) => sourceLabel(item, state.conversations, state.projects, state.agents);

  private renderCreate() {
    clear(this.create, createRow(this.created, this.project));
  }

  /** Grid or list, remembered on this computer. */
  private setView(view: GalleryView) {
    if (view === this.view) return;
    this.view = view;
    galleryView.set(view);
    this.render();
  }

  private render() {
    for (const v of ['grid', 'list'] as const) {
      this.viewButtons[v].classList.toggle('active', v === this.view);
      this.viewButtons[v].setAttribute('aria-pressed', String(v === this.view));
    }
    this.grid.className = this.view === 'list' ? 'gallery-list' : 'gallery-grid';
    this.previews.reset();
    if (!this.loaded) {
      clear(this.grid, skeleton({ cards: 6 }));
      return;
    }
    const types = typeOptions(this.items);
    this.typeSelect.hidden = !types.length;
    // In a project's Files tab, an empty gallery shows no controls: the empty state says it all.
    const controls = this.el.querySelector<HTMLElement>('.gallery-controls');
    if (controls) controls.hidden = (!!this.options.embedded || !!this.lock) && !this.items.length;
    if (!this.items.length) {
      this.originSelect.hidden = true;
      clear(this.typeSelect);
      clear(this.count);
      clear(this.grid, this.empty());
      return;
    }
    if (!types.some((t) => t.value === this.kind)) this.kind = 'all';
    // Each type's name as the interface shows it, with its count: "Documentos · 4".
    clear(
      this.typeSelect,
      types.map((t) => h('option', { value: t.value }, `${typeName(t.label)} · ${t.count}`))
    );
    this.typeSelect.value = this.kind;
    this.renderOrigins();
    const started = performance.now();
    const shown = filterGallery(this.items, { kind: this.kind, query: this.query, sort: this.sort, origin: this.origin, sourceOf: this.sourceOf });
    this.count.textContent = shownCount(shown.length);
    // Only skills, under All types: the gallery is as empty as one without them.
    const none = this.kind === 'all' && !this.query && !this.made() ? this.empty() : h('p', { class: 'muted empty-line' }, 'No artifact matches.');
    clear(this.grid, shown.length ? shown.map((item) => (this.view === 'list' ? this.row(item) : this.card(item))) : none);
    if (perfOn) logInfo(`[Cortex perf] gallery: ${shown.length} cards drawn in ${Math.round(performance.now() - started)} ms (${this.view})`);
  }

  /**
   * The Origin filter: all, then each repository ("All of …") and its tasks, then the agents whose
   * runs made artifacts (R6.8); a choice gone falls back to all.
   */
  private renderOrigins() {
    const repos = originChoices(this.items);
    const agents = agentChoices(this.items, state.agents);
    const values = new Set<string>(['all', ...repos.flatMap((r) => [r.value, ...r.tasks.map((t) => t.value)])]);
    if (agents.length) for (const v of ['agents', ...agents.map((a) => a.value)]) values.add(v);
    if (!values.has(this.origin)) this.origin = 'all';
    this.originSelect.hidden = !repos.length && !agents.length;
    clear(
      this.originSelect,
      h('option', { value: 'all' }, 'All origins'),
      agents.length
        ? h(
            'optgroup',
            // A label is an attribute, which the page's translation does not reach.
            { label: typeName('Agent runs') },
            h('option', { value: 'agents' }, 'All agent runs'),
            agents.map((a) => h('option', { value: a.value }, a.name))
          )
        : null,
      repos.map((r) =>
        h(
          'optgroup',
          { label: r.name },
          h('option', { value: r.value }, `All of ${r.name}`),
          r.tasks.map((t) => h('option', { value: t.value }, `Task ${t.name}`))
        )
      )
    );
    this.originSelect.value = this.origin;
  }

  private time(item: GalleryItem): string {
    return timeLine(item, new Date(), interfaceLanguage());
  }

  /** Export and More, for a card and a row. */
  private actions(item: GalleryItem, cls: string): HTMLElement {
    const exportBtn = isSkill(item) ? null : iconButton({ icon: 'download', title: 'Export', size: 'sm', onClick: () => void exportArtifactMenu(exportBtn!, item.id) });
    const more = iconButton({ icon: 'more', title: 'More actions', size: 'sm', onClick: () => this.moreMenu(more, item) });
    return h('div', { class: cls }, exportBtn, more);
  }

  /** What a screen reader hears after the title: the type and where it came from. */
  private description(item: GalleryItem): HTMLElement {
    const source = this.sourceOf(item);
    return h('span', { class: 'gallery-sr', id: `gallery-desc-${++describedBy}` }, kindDef(item.artifactType).label, source ? `, ${source}` : '');
  }

  /** A grid card: the miniature in its frame, with the type badge and actions on it, then the title and time line. */
  private card(item: GalleryItem): HTMLElement {
    const def = kindDef(item.artifactType);
    const open = () => void this.open(item);
    const desc = this.description(item);
    const frame = h('div', { class: 'gallery-frame', inert: true });
    const card = h(
      'article',
      { class: `gallery-card kind-${item.artifactType}`, 'data-id': item.id, 'aria-describedby': desc.id },
      h(
        'div',
        { class: 'gallery-preview-wrap' },
        h('button', { type: 'button', class: 'gallery-preview', title: 'Open', 'aria-label': 'Open', on: { click: open } }, frame),
        h('span', { class: 'gallery-badge', title: def.label, role: 'img', 'aria-label': def.label }, icon(def.icon, 13)),
        this.actions(item, 'gallery-card-actions')
      ),
      h('button', { type: 'button', class: 'gallery-title no-translate', title: item.title || 'Untitled', on: { click: open } }, h('strong', {}, item.title || 'Untitled')),
      h('small', { class: 'muted gallery-time' }, this.time(item)),
      classificationBadge(item.classification),
      desc
    );
    this.previews.add(card, frame, item);
    return card;
  }

  /** A list row: a small type tile (the image itself for an image), title, type · source · time, actions. */
  private row(item: GalleryItem): HTMLElement {
    const def = kindDef(item.artifactType);
    const source = this.sourceOf(item);
    const open = () => void this.open(item);
    const tile = item.artifactType === 'image' ? h('img', { class: 'gallery-thumb', src: imageUrl(item.id), alt: '', loading: 'lazy' }) : icon(def.icon, 18);
    return h(
      'article',
      { class: `gallery-row kind-${item.artifactType}`, 'data-id': item.id },
      h('button', { type: 'button', class: 'gallery-row-tile', title: 'Open', 'aria-label': 'Open', on: { click: open } }, tile),
      h(
        'div',
        { class: 'gallery-meta' },
        h('button', { type: 'button', class: 'gallery-title no-translate', title: item.title || 'Untitled', on: { click: open } }, h('strong', {}, item.title || 'Untitled')),
        h(
          'small',
          { class: 'muted gallery-line' },
          h('span', { class: 'gallery-type' }, icon(def.icon, 12), def.label),
          source ? h('span', { class: 'gallery-source' }, source) : null,
          h('span', { class: 'gallery-time' }, this.time(item)),
          classificationBadge(item.classification)
        )
      ),
      this.actions(item, 'gallery-row-actions')
    );
  }

  private async open(item: GalleryItem) {
    if (isSkill(item)) return this.openSkill(item);
    if (!(await openArtifact(item.id))) {
      toast('This artifact could not be opened.', 'error');
      return;
    }
    // The panel recorded the open; the card says so without drawing the gallery again.
    item.opened = new Date().toISOString();
    const time = this.grid.querySelector(`[data-id="${CSS.escape(item.id)}"] .gallery-time`);
    if (time) time.textContent = this.time(item);
  }

  /** A skill opens in its editor, where it is changed or deleted (Competências owns it). */
  private async openSkill(item: GalleryItem) {
    const skill = (await api.skills()).find((s) => s.name === item.title && s.origin === 'user');
    if (!skill) return void toast('This skill is no longer in Skills.', 'error');
    await editSkill(skill, () => void this.reload());
  }

  private moreMenu(anchor: HTMLElement, item: GalleryItem) {
    const chat = item.chatId ? state.conversations.find((c) => c.id === item.chatId) : undefined;
    const entry = (ic: string, label: string, run: () => void, danger = false) =>
      h(
        'button',
        {
          class: `menu-item${danger ? ' danger' : ''}`,
          on: {
            click: () => {
              close();
              run();
            },
          },
        },
        icon(ic, 16),
        h('span', {}, label)
      );
    const close = popover(
      anchor,
      h(
        'div',
        { class: 'menu' },
        chat ? entry('chat', 'Open its chat', () => navigate({ kind: 'chat', id: chat.id })) : null,
        item.task?.copyable ? entry('download', 'Copy to repository', () => void this.copy(item)) : null,
        chat || item.task?.copyable ? h('div', { class: 'menu-sep' }) : null,
        ...(classifies(item.classification)
          ? [
              ...classificationItems(
                item.classification,
                () => close(),
                (c) => void this.classify(item, c)
              ),
              h('div', { class: 'menu-sep' }),
            ]
          : []),
        item.artifactType === 'app' ? savedDataItem(item.id, item.title, () => close()) : null,
        isSkill(item) ? entry('skill', 'Edit in Skills', () => void this.openSkill(item)) : entry('trash', 'Delete', () => void this.remove(item), true)
      ),
      'below',
      { focus: true }
    );
  }

  /** Copies a task's artifact into its worktree, then shows the file in the task's Changes panel. */
  private async copy(item: GalleryItem) {
    const path = await copyToRepository(item);
    const task = item.task;
    if (path && task?.chatId && task.worktree) openChanges(task.chatId, task.repoName ?? task.worktree, undefined, path);
  }

  /** Sets the classification, then draws the gallery again with the card's badge. */
  private async classify(item: GalleryItem, c: Classification) {
    if (!(await setClassification(item.id, c))) return;
    item.classification = c;
    this.render();
    // The panel beside the gallery shows this artifact: it opens again with the new badge.
    if (openPanelId() === item.id) void openArtifact(item.id);
  }

  /** Deletes after the person confirms; the chat it came from stays. */
  private async remove(item: GalleryItem) {
    if (!(await confirmDialog('Delete this artifact?', deleteBody(item)))) return;
    try {
      await invoke('chat_delete_artifact', { id: item.id });
    } catch (e) {
      reportError(e);
      return;
    }
    if (openPanelId() === item.id) closePanel();
    this.items = this.items.filter((i) => i.id !== item.id);
    this.render();
    this.options.onCount?.(this.made());
    this.changed();
    toast('Artifact deleted.');
  }

  /** What `update()` follows: the advanced switch (the Create row) and the sources shown. */
  private shownState = '';

  update() {
    // A chat renamed or deleted changes the sources; the advanced switch changes the Create row.
    // Anything else leaves the gallery as it is, so its miniatures are not drawn again.
    const now = `${showAdvanced.get()}|${this.items.map(this.sourceOf).join('|')}`;
    if (now === this.shownState) return;
    this.shownState = now;
    this.renderCreate();
    if (this.loaded) this.render();
  }

  dispose() {
    this.previews.dispose();
    setPanelHost(null);
  }
}
