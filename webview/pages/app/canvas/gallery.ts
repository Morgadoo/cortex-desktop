/**
 * The Artefactos gallery (R2.12, report 09 §9.2): the Library's Artifacts tab, one card per
 * artifact of the store with its type, title, source, date and a cheap preview; a filter by type,
 * search and sort, and by repository or code task when some came from one (R3.11); Open (the
 * artifact panel, beside the gallery), Export (the panel's own list), Open its chat, Copy to
 * repository (a task's artifact) and Delete (after a confirmation); and the Create menu (§9.5).
 * It replaces the former Resources and Apps pages. What it shows is decided in `gallery-model.ts`.
 */
import { invoke, reportError } from '../core/call';
import { daysAgo } from '../core/clock';
import { translate } from '../core/i18n';
import { showAdvanced } from '../core/prefs';
import { navigate, state } from '../core/state';
import { newChatFor } from '../shell/nav';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, popover, toast } from '../ui/overlay';
import { button, emptyState, iconButton, pageHeader } from '../ui/ui';
import { exportArtifactMenu, imageUrl, openArtifact } from './artifact-panel';
import { createTypes, deleteQuestion, filterGallery, kindCounts, kindDef, originChoices, shownCount, sourceLabel, type GalleryItem, type GallerySort, type KindFilter, type OriginFilter } from './gallery-model';
import { copyToRepository } from '../chat/deliverables';
import { openChanges } from '../chat/changes';
import { closePanel, openPanelId, setPanelHost } from './side-panel';

/** The Create menu under `anchor`: a new chat set up to make the chosen type. */
function createMenu(anchor: HTMLElement) {
  const close = popover(
    anchor,
    h(
      'div',
      { class: 'menu' },
      createTypes(showAdvanced.get()).map((t) =>
        h(
          'button',
          {
            class: 'menu-item',
            on: {
              click: () => {
                close();
                newChatFor(translate(t.starter) ?? t.starter, t.mode);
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

function createButton(variant: 'primary' | 'secondary'): HTMLButtonElement {
  const b = button({ variant, size: 'sm', icon: 'plus', label: 'Create', title: 'Create an artifact in a new chat' });
  b.addEventListener('click', () => createMenu(b));
  return b;
}

export class GalleryPage {
  readonly el = h('div', { class: 'page gallery' });
  readonly key = 'page:gallery';
  private items: GalleryItem[] = [];
  private loaded = false;
  private kind: KindFilter = 'all';
  private query = '';
  private sort: GallerySort = 'newest';
  private origin: OriginFilter = 'all';
  /** By repository or task; drawn only when some artifact came from a code task. */
  private originSelect = h('select', { class: 'input gallery-origin', 'aria-label': 'Origin', hidden: true });
  private chips = h('div', { class: 'gallery-chips', role: 'group', 'aria-label': 'Filter by type' });
  private grid = h('div', { class: 'gallery-grid' });
  private count = h('span', { class: 'muted small gallery-count' });
  private panel = h('aside', { class: 'gallery-panel' });

  /** `changed` is told after a delete, so the Library's counts follow. */
  constructor(private readonly changed: () => void = () => {}) {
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
    this.originSelect.addEventListener('change', () => {
      this.origin = this.originSelect.value as OriginFilter;
      this.render();
    });
    this.el.append(
      h(
        'div',
        { class: 'gallery-main' },
        pageHeader('Artifacts', 'What you made with the assistant: documents, presentations, sheets, apps and images. Open, export or delete them here.', createButton('primary')),
        h('div', { class: 'gallery-toolbar' }, h('div', { class: 'search-wrap gallery-search' }, icon('search', 16), search), this.originSelect, sort),
        this.chips,
        this.count,
        this.grid,
        h('p', { class: 'muted small gallery-note' }, 'Files your chats saved, such as code results, are in each chat’s Outputs panel.')
      ),
      this.panel
    );
    // Artifacts open in the panel beside the gallery, as beside a chat.
    setPanelHost((content) => {
      clear(this.panel, content);
      this.el.classList.toggle('with-panel', content !== null);
    });
    this.render();
    void this.load();
  }

  private async load() {
    try {
      this.items = await invoke<GalleryItem[]>('chat_gallery');
    } catch (e) {
      reportError(e);
    }
    this.loaded = true;
    this.render();
  }

  private sourceOf = (item: GalleryItem) => sourceLabel(item, state.conversations, state.projects);

  private render() {
    if (!this.loaded) {
      clear(this.grid, h('p', { class: 'muted' }, 'Loading…'));
      return;
    }
    if (!this.items.length) {
      this.originSelect.hidden = true;
      clear(this.chips);
      clear(this.count);
      clear(this.grid, emptyState('grid', 'No artifacts yet', 'You have no artifacts yet. Ask for a document, a sheet or an app in a chat and it shows here.', createButton('primary')));
      return;
    }
    const chips = kindCounts(this.items);
    if (!chips.some((c) => c.kind === this.kind)) this.kind = 'all';
    clear(
      this.chips,
      chips.map((c) =>
        h(
          'button',
          {
            type: 'button',
            class: `tab${c.kind === this.kind ? ' active' : ''}`,
            'aria-pressed': String(c.kind === this.kind),
            'data-kind': c.kind,
            on: {
              click: () => {
                this.kind = c.kind;
                this.render();
              },
            },
          },
          icon(c.icon, 14),
          c.label,
          h('span', { class: 'tab-count' }, String(c.count))
        )
      )
    );
    this.renderOrigins();
    const shown = filterGallery(this.items, { kind: this.kind, query: this.query, sort: this.sort, origin: this.origin, sourceOf: this.sourceOf });
    this.count.textContent = shownCount(shown.length);
    clear(this.grid, shown.length ? shown.map((item) => this.card(item)) : h('p', { class: 'muted empty-line' }, 'No artifact matches.'));
  }

  /** The Origin filter: all, then each repository ("All of …") and its tasks; a choice gone falls back to all. */
  private renderOrigins() {
    const repos = originChoices(this.items);
    const values = new Set<string>(['all', ...repos.flatMap((r) => [r.value, ...r.tasks.map((t) => t.value)])]);
    if (!values.has(this.origin)) this.origin = 'all';
    this.originSelect.hidden = !repos.length;
    clear(
      this.originSelect,
      h('option', { value: 'all' }, 'All origins'),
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

  private preview(item: GalleryItem): HTMLElement {
    const def = kindDef(item.artifactType);
    if (item.artifactType === 'image') return h('img', { class: 'gallery-thumb', src: imageUrl(item.id), alt: '', loading: 'lazy' });
    if (item.excerpt) return h('div', { class: 'gallery-excerpt no-translate', 'aria-hidden': 'true' }, item.excerpt);
    return h('div', { class: 'gallery-icon' }, icon(def.icon, 26));
  }

  private card(item: GalleryItem): HTMLElement {
    const def = kindDef(item.artifactType);
    const source = this.sourceOf(item);
    const open = () => void this.open(item);
    const exportBtn = iconButton({ icon: 'download', title: 'Export', size: 'sm', onClick: () => void exportArtifactMenu(exportBtn, item.id) });
    const more = iconButton({ icon: 'more', title: 'More actions', size: 'sm', onClick: () => this.moreMenu(more, item) });
    return h(
      'article',
      { class: `gallery-card kind-${item.artifactType}`, 'data-id': item.id },
      h('button', { type: 'button', class: 'gallery-preview', title: 'Open', 'aria-label': 'Open', on: { click: open } }, this.preview(item)),
      h(
        'div',
        { class: 'gallery-meta' },
        h('button', { type: 'button', class: 'gallery-title no-translate', on: { click: open } }, h('strong', {}, item.title || 'Untitled')),
        h('small', { class: 'muted gallery-line' }, h('span', { class: 'gallery-type' }, icon(def.icon, 12), def.label), h('span', {}, daysAgo(item.modified))),
        source ? h('small', { class: 'muted gallery-source' }, source) : null
      ),
      h('div', { class: 'gallery-actions' }, button({ variant: 'subtle', size: 'sm', label: 'Open', onClick: open }), h('span', { class: 'spacer' }), exportBtn, more)
    );
  }

  private async open(item: GalleryItem) {
    if (!(await openArtifact(item.id))) toast('This artifact could not be opened.', 'error');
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
        entry('trash', 'Delete', () => void this.remove(item), true)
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

  /** Deletes after the person confirms; the chat it came from stays. */
  private async remove(item: GalleryItem) {
    if (!(await confirmDialog('Delete this artifact?', deleteQuestion(item.title, item.versions)))) return;
    try {
      await invoke('chat_delete_artifact', { id: item.id });
    } catch (e) {
      reportError(e);
      return;
    }
    if (openPanelId() === item.id) closePanel();
    this.items = this.items.filter((i) => i.id !== item.id);
    this.render();
    this.changed();
    toast('Artifact deleted.');
  }

  update() {
    // A chat renamed or deleted changes the sources; the advanced switch changes the Create menu only when opened.
    if (this.loaded) this.render();
  }

  dispose() {
    setPanelHost(null);
  }
}
