/**
 * The Library's Memories and Pages tabs (`pages/library.ts`): the short facts the assistant keeps,
 * and the longer pages the model and the user write, each with its editor. In a project scope
 * (R4.8) Memories lists only the facts that apply in that project.
 */
import { entryClassification } from '../canvas/classification';
import { api, type Memories } from '../core/api';
import type { EntryClass } from '../core/generated/ipc';
import { translate } from '../core/i18n';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { markdown } from '../ui/markdown';
import { confirmDialog, modal } from '../ui/overlay';
import { improveButton } from '../chat/improve';
import { restoreButton } from '../canvas/versions';
import { memoryChat, memoryOrigin, memoryText } from './memory-origin';
import { button, emptyState, iconButton, modalHeader, pageHeader, switchInput } from '../ui/ui';
import { learningRows } from './learning';
import { call, invoke, reported, shown } from '../core/call';
import { plural } from '../core/plural';
import { memoryProject } from '../core/library';
import { shortDate } from '../core/locale';

export interface KnowledgePageData extends EntryClass {
  id: string;
  title: string;
  body: string;
  author: string;
  sources: string[];
  updatedAt: string;
}

export const knowledgeApi = {
  pages: () => invoke<KnowledgePageData[]>('chat_knowledge_pages'),
  save: (id: string | null, title: string, body: string) => invoke<KnowledgePageData[]>('chat_save_knowledge_page', { id, title, body }),
  remove: (id: string) => invoke<KnowledgePageData[]>('chat_delete_knowledge_page', { id }),
};

/** What a page names as its sources; the chats it came from are references, which only count for who may read it. */
const named = (page: KnowledgePageData) => page.sources.filter((s) => !s.startsWith('<chat id='));

const MEMORY_CATEGORIES: [string, string][] = [
  ['preference', 'Preference'],
  ['work', 'Work'],
  ['person', 'Person'],
  ['project', 'Project'],
  ['habit', 'Habit'],
  ['fact', 'Fact'],
];

/** A knowledge page's editor: title and Markdown, with a live preview. */
function editKnowledgePage(page: KnowledgePageData | null, onSaved: (pages: KnowledgePageData[]) => void) {
  void modal((close) => {
    const title = h('input', { class: 'input', value: page?.title ?? '', placeholder: 'Acme account' });
    const area = h('textarea', { class: 'input textarea mono canvas-editor' });
    area.value = page?.body ?? '';
    const preview = h('div', { class: 'markdown canvas-preview' });
    const renderPreview = () => preview.replaceChildren(markdown(area.value || (translate('*Nothing yet.*') ?? '*Nothing yet.*')));
    area.addEventListener('input', renderPreview);
    renderPreview();
    const save = async () => {
      try {
        onSaved(await reported(knowledgeApi.save(page?.id ?? null, title.value, area.value)));
        close();
      } catch {
        // Already shown.
      }
    };
    const improve = improveButton(area, renderPreview, page?.id);
    return h(
      'div',
      { class: 'canvas-modal' },
      modalHeader(title, close),
      h('div', { class: 'canvas-split' }, area, preview),
      page && named(page).length ? h('p', { class: 'muted knowledge-sources' }, `Sources: ${named(page).join(' · ')}`) : null,
      h(
        'div',
        { class: 'dialog-actions canvas-actions' },
        improve,
        h('span', { class: 'hint' }, 'Markdown'),
        h('span', { class: 'spacer' }),
        button({ variant: 'secondary', label: 'Cancel', onClick: close }),
        button({ variant: 'primary', label: 'Save', onClick: () => void save() })
      )
    );
  }, true);
}

/** Writes a new knowledge page; `onSaved` gets every page once it is saved. */
export function newKnowledgePage(onSaved: (pages: KnowledgePageData[]) => void) {
  editKnowledgePage(null, onSaved);
}

/** What one tab shows: the facts (Memories) or the pages (Pages). */
export type KnowledgeKind = 'facts' | 'pages';

export class KnowledgePage {
  readonly el = h('div', { class: 'page' });
  readonly key = 'page:knowledge';
  private memories: Memories = { enabled: true, update: true, items: [], keepSensitiveOut: true };
  private memoryQuery = '';
  private memorySource: 'all' | 'you' | 'assistant' = 'all';
  private memoryCategory = '';
  private memoryDays = 0;
  private pages: KnowledgePageData[] = [];
  private readonly tab: KnowledgeKind;
  private body = h('div', { class: 'knowledge' });
  /** Hidden while there are no memories. */
  private readonly clearAll = h('button', { class: 'btn btn-danger', hidden: true }, 'Delete all');

  /** `project`: show only the facts that apply in that project, and add new ones to it. */
  constructor(
    only: KnowledgeKind,
    private readonly project: string | null = null
  ) {
    this.tab = only;
    const clearAll = this.clearAll;
    clearAll.addEventListener('click', async () => {
      if (await confirmDialog('Delete all knowledge?', 'All memories are deleted. Earlier versions stay in Versions, and your pages stay.', 'Delete all')) {
        this.set(await api.deleteMemory(null));
      }
    });
    const newPage = button({ variant: 'primary', icon: 'plus', label: 'New page', onClick: () => editKnowledgePage(null, (p) => this.setPages(p)) });
    // Every change to the pages or the facts keeps what it replaced; this brings one back.
    const history = restoreButton(
      () => (this.tab === 'pages' ? { kind: 'knowledge', id: 'pages' } : { kind: 'memories', id: 'all' }),
      () => {
        void api.memories().then((m) => this.set(m));
        void knowledgeApi.pages().then((p) => this.setPages(p));
      }
    );
    this.el.append(
      only === 'pages'
        ? pageHeader('Pages', 'Longer notes the assistant recalls when they are relevant. It writes them as you chat; you can edit them.', newPage, history)
        : project
          ? // The switches and "Delete all" act on every fact, so they stay in Everything.
            pageHeader('Memories', 'Facts that apply only in this project. The assistant saves them as you chat in it; you can add, edit and remove them.', history)
          : pageHeader('Memories', 'The assistant keeps four facts in mind and looks up others when needed. You can edit or remove them.', history, clearAll),
      this.body
    );
    void api.memories().then((m) => this.set(m));
    void knowledgeApi.pages().then((p) => this.setPages(p));
  }

  private setPages(pages: KnowledgePageData[]) {
    this.pages = pages;
    this.render();
  }

  private renderPages(): HTMLElement {
    if (!this.pages.length) {
      return emptyState('book', 'No pages yet', 'Pages hold longer context: a project, a client, how you like reports. Ask “keep this as a knowledge page”, or create one.');
    }
    const sorted = [...this.pages].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
    return h(
      'div',
      { class: 'knowledge-pages' },
      sorted.map((p) =>
        h(
          'div',
          { class: 'knowledge-card', on: { click: () => editKnowledgePage(p, (all) => this.setPages(all)) } },
          h(
            'div',
            { class: 'knowledge-card-head' },
            icon('book', 16),
            h('strong', {}, p.title),
            h('span', { class: 'spacer' }),
            entryClassification(p, () => void knowledgeApi.pages().then((all) => this.setPages(all))),
            iconButton({
              icon: 'trash',
              title: 'Delete page',
              size: 'sm',
              onClick: async (e) => {
                e.stopPropagation();
                if (await confirmDialog(`Delete “${p.title}”?`, 'The assistant will no longer recall it.', 'Delete')) this.setPages(await knowledgeApi.remove(p.id));
              },
            })
          ),
          h('p', { class: 'muted knowledge-excerpt' }, p.body.replace(/[#*_`>]/g, '').slice(0, 220) || 'Empty page'),
          h(
            'div',
            { class: 'knowledge-meta' },
            h('span', {}, p.author === 'assistant' ? 'Written by the assistant' : 'Written by you'),
            h('span', {}, shortDate(p.updatedAt)),
            named(p).length ? h('span', {}, plural(named(p).length, { one: '{0} source', other: '{0} sources' })) : null
          )
        )
      )
    );
  }

  private set(memories: Memories) {
    this.memories = memories;
    // Nothing to delete: no "Delete all".
    this.clearAll.hidden = memories.items.length === 0;
    this.render();
  }

  private render() {
    const m = this.memories;
    const items = this.project ? m.items.filter((i) => memoryProject(i.scope) === this.project) : m.items;
    const toggle = h(
      'section',
      { class: 'card' },
      h(
        'div',
        { class: 'setting-row' },
        h('div', {}, h('strong', {}, 'Use knowledge'), h('small', { class: 'muted' }, 'Let the assistant use the facts and pages below in new chats.')),
        switchInput(m.enabled, async (v) => this.set(await api.setMemoryEnabled(v)))
      ),
      h(
        'div',
        { class: 'setting-row' },
        h('div', {}, h('strong', {}, 'Save new facts'), h('small', { class: 'muted' }, 'Let the assistant add, change and remove facts and pages as you talk. Off: it uses what is here but changes nothing; you can still edit it yourself.')),
        switchInput(m.update ?? true, async (v) => this.set(await invoke<Memories>('chat_set_memory_update', { update: v })))
      ),
      h(
        'div',
        { class: 'setting-row' },
        h('div', {}, h('strong', {}, 'Keep sensitive data out'), h('small', { class: 'muted' }, 'The assistant does not save card numbers, bank accounts, passwords, PINs or keys to knowledge, and tells you when it left something out.')),
        switchInput(m.keepSensitiveOut ?? true, async (v) => this.set(await invoke<Memories>('chat_set_keep_sensitive_out', { on: v })))
      ),
      learningRows()
    );
    const input = h('input', { class: 'input', placeholder: 'Add something the assistant should know, e.g. “I work in renewable energy regulation”' });
    const add = async () => {
      if (!input.value.trim()) return;
      try {
        this.set(await reported(api.addMemory(input.value, this.project)));
      } catch {
        // Already shown.
      }
    };
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') void add();
    });
    const adder = h('div', { class: 'memory-add' }, input, h('button', { class: 'btn btn-primary', on: { click: () => void add() } }, 'Add'));
    // Filters (LobeHub): who saved a fact, when, and words in it.
    const query = h('input', { class: 'input small memory-find', type: 'search', placeholder: 'Find a fact', value: this.memoryQuery });
    query.addEventListener('input', () => {
      this.memoryQuery = query.value;
      this.render();
      const again = this.el.querySelector<HTMLInputElement>('.memory-find');
      again?.focus();
      again?.setSelectionRange(again.value.length, again.value.length);
    });
    const chip = (value: 'all' | 'you' | 'assistant', label: string) =>
      h(
        'button',
        {
          class: `chip-btn${this.memorySource === value ? ' active' : ''}`,
          on: {
            click: () => {
              this.memorySource = value;
              this.render();
            },
          },
        },
        label
      );
    const sinceChip = (days: number, label: string) =>
      h(
        'button',
        {
          class: `chip-btn${this.memoryDays === days ? ' active' : ''}`,
          on: {
            click: () => {
              this.memoryDays = days;
              this.render();
            },
          },
        },
        label
      );
    const filters =
      items.length > 3
        ? h(
            'div',
            { class: 'memory-filters' },
            query,
            chip('all', 'All'),
            chip('you', 'Added by you'),
            chip('assistant', 'Saved by the assistant'),
            sinceChip(0, 'Any time'),
            sinceChip(30, 'Last 30 days'),
            (() => {
              const pick = h(
                'select',
                { class: 'memory-category' },
                h('option', { value: '' }, 'Every subject'),
                MEMORY_CATEGORIES.map(([v, l]) => h('option', { value: v, selected: this.memoryCategory === v }, l))
              );
              pick.addEventListener('change', () => {
                this.memoryCategory = pick.value;
                this.render();
              });
              return pick;
            })()
          )
        : null;
    const since = this.memoryDays ? Date.now() - this.memoryDays * 86_400_000 : 0;
    const words = this.memoryQuery.toLowerCase().split(/\s+/).filter(Boolean);
    const matching = items.filter(
      (i) =>
        (this.memorySource === 'all' || i.source === (this.memorySource === 'assistant' ? 'assistant' : 'user')) &&
        (!since || Date.parse(i.createdAt) >= since) &&
        (!this.memoryCategory || i.category === this.memoryCategory) &&
        words.every((w) => i.text.toLowerCase().includes(w))
    );
    const list = items.length
      ? h(
          'div',
          { class: 'memory-list' },
          filters,
          matching.length ? null : h('p', { class: 'muted' }, 'No fact matches.'),
          [...matching].reverse().map((item) => {
            const text = memoryText(item);
            const edit = h('button', { class: 'icon-btn small', title: 'Edit' }, icon('edit', 15));
            edit.addEventListener('click', () => {
              const field = h('input', { class: 'input small', value: item.text });
              let done = false;
              const commit = async () => {
                if (done) return;
                done = true;
                if (field.value.trim() === item.text) return this.render();
                try {
                  this.set(await reported(api.updateMemory(item.id, field.value)));
                } catch {
                  this.render();
                }
              };
              field.addEventListener('keydown', (e) => {
                if (e.key === 'Enter') void commit();
                if (e.key === 'Escape') {
                  done = true;
                  this.render();
                }
              });
              field.addEventListener('blur', () => void commit());
              text.replaceWith(field);
              field.focus();
            });
            // Filing (LobeHub's memory categories, weight and confidence).
            const file = (category: string, importance: number, confirmed = false) =>
              void call<Memories>('chat_file_memory', { id: item.id, category, importance, confirmed })
                .then((m) => this.set(m))
                .catch(shown);
            const category = h(
              'select',
              { class: 'memory-category', title: 'What it is about' },
              h('option', { value: '' }, 'Other'),
              MEMORY_CATEGORIES.map(([v, l]) => h('option', { value: v, selected: item.category === v }, l))
            );
            category.addEventListener('change', () => file(category.value, item.importance ?? 2));
            const weight = item.importance ?? 2;
            const importance = h('button', { class: `memory-weight w${weight}`, title: `Importance: ${['', 'a detail', 'normal', 'high priority'][weight]} (click to change)` }, '●'.repeat(weight) + '○'.repeat(3 - weight));
            importance.addEventListener('click', () => file(item.category ?? '', (weight % 3) + 1));
            const inferred =
              item.confidence === 'inferred' ? h('button', { class: 'memory-inferred', title: 'The assistant concluded this. Click to confirm it is right.', on: { click: () => file(item.category ?? '', weight, true) } }, 'inferred') : null;
            return h(
              'div',
              { class: 'memory-row' },
              memoryOrigin(item),
              text,
              inferred,
              category,
              importance,
              h('span', { class: 'muted memory-date' }, shortDate(item.createdAt)),
              memoryChat(item.conversation),
              entryClassification(item, () => void api.memories().then((all) => this.set(all))),
              edit,
              h('button', { class: 'icon-btn small', title: 'Delete', on: { click: async () => this.set(await api.deleteMemory(item.id)) } }, icon('trash', 15))
            );
          })
        )
      : this.project
        ? emptyState('book', 'No facts in this project yet', 'The assistant saves facts here as you chat in this project. You can also add one above.')
        : emptyState('book', 'Nothing saved yet', 'The assistant saves lasting facts as you chat, like your role, your projects and how you like answers.');
    // The memories themselves first (UX audit), then the switches that govern both kinds.
    clear(this.body, ...(this.tab === 'pages' ? [this.renderPages()] : this.project ? [adder, list] : [adder, list, toggle]));
  }

  update() {}
}
