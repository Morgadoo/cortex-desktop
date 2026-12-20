/**
 * All chats in one place (LobeHub's topic panel): status tabs (all, unread, pinned, scheduled
 * runs, archived), a search, and a list or a card view, with the actions each chat needs.
 */
import { api, type ConversationSummary } from '../core/api';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { timeLabel } from '../core/clock';
import { navigate, state, changed } from '../core/state';
import { pageHeader } from '../ui/ui';
import { choice, textPref } from '../core/prefs';

import { chatHistory, inStatus, matches, type Status, type Layout, type Scope } from '../core/chat-organisation';
import { GroupStrip } from './chat-groups';
import { projectBadge, projectPicker } from '../ui/chat-project';
import { listScope, noProject } from '../core/project-owners';

const STATUSES: [Status, string][] = [
  ['all', 'All'],
  ['unread', 'Unread'],
  ['pinned', 'Pinned'],
  ['runs', 'Scheduled runs'],
  ['archived', 'Archived'],
];

function stored<T extends string>(key: string, fallback: T, allowed: readonly T[]): T {
  return choice(key, allowed, fallback).get();
}

function keep(key: string, value: string) {
  textPref(key).set(value);
}

// A history entry owns its filters. A fresh visit starts with all projects.
export class ChatsPage {
  readonly el = h('div', { class: 'page chats-page' });
  readonly key = listScope() ? `page:chats:${listScope()}` : 'page:chats';
  private status: Status = stored(
    'cortex.chatsTab',
    'all',
    STATUSES.map(([s]) => s)
  );
  private layout: Layout = stored('cortex.chatsLayout', 'list', ['list', 'cards'] as const);
  private project: Scope = listScope() === noProject ? null : listScope();
  private query = '';
  private search = h('input', { class: 'input', placeholder: 'Search chat titles and tags' });
  private scope = h('div', {});
  private tabs = h('div', { class: 'tabs' });
  private views = h('div', { class: 'view-switch' });
  private body = h('div', {});

  private groups = new GroupStrip(
    () => this.update(),
    (id) => this.focusRow(id)
  );
  private entry = state.view;
  private focusId = '';
  dispose() {
    chatHistory.set(this.entry, { project: this.project, group: this.groups.scope, query: this.search.value, layout: this.layout, status: this.status, scroll: this.el.scrollTop, id: this.focusId });
  }
  constructor() {
    const search = this.search;
    const saved = chatHistory.get(this.entry);
    if (saved) {
      this.groups.scope = saved.group;
      this.project = saved.project;
      this.layout = saved.layout;
      this.status = saved.status;
      search.value = saved.query;
      this.query = saved.query.trim().toLowerCase();
    }
    this.el.addEventListener(
      'click',
      (e) => {
        this.focusId = (e.target as Element).closest<HTMLElement>('[data-chat-id]')?.dataset.chatId ?? '';
      },
      true
    );
    search.addEventListener('input', () => {
      this.query = search.value.trim().toLowerCase();
      this.update();
    });
    this.el.append(
      pageHeader('Chats', 'Every chat, by status. Archived chats stay searchable here.'),
      h('div', { class: 'tasks-bar' }, this.tabs, this.views),
      h('div', { class: 'toolbar' }, this.scope, h('div', { class: 'search-wrap' }, icon('search', 16), search)),
      this.groups.el,
      this.body
    );
    void this.groups.load().then(() => {
      if (saved && this.el.isConnected) {
        this.el.scrollTop = saved.scroll;
        this.focusRow(saved.id);
      }
    });
    this.update();
  }

  private focusRow(id: string) {
    if (!this.el.isConnected) return;
    (this.body.querySelector<HTMLElement>(`[data-chat-id="${CSS.escape(id)}"] .run-title`) ?? this.search).focus({ preventScroll: true });
  }
  update() {
    const active = document.activeElement;
    const row = active && this.body.contains(active) ? active.closest<HTMLElement>('[data-chat-id]')?.dataset.chatId : undefined;
    this.render();
    if (row) this.focusRow(row);
  }
  private render() {
    clear(
      this.scope,
      projectPicker(this.project, (value) => {
        this.project = value;
        this.update();
      })
    );
    const all = state.conversations
      .map((c) => (c.confidential ? { ...c, title: 'Confidential chat', preview: '' } : c))
      .filter((c) => matches(c, this.project, this.query, this.groups.scope, this.groups.data.membership));
    clear(
      this.tabs,
      STATUSES.map(([s, label]) => {
        const n = all.filter((c) => inStatus(c, s)).length;
        return h(
          'button',
          {
            class: `tab${this.status === s ? ' active' : ''}`,
            on: {
              click: () => {
                this.status = s;
                keep('cortex.chatsTab', s);
                this.update();
              },
            },
          },
          label,
          h('span', { class: 'tab-count' }, String(n))
        );
      })
    );
    clear(
      this.views,
      (
        [
          ['list', 'list', 'List'],
          ['cards', 'grid', 'Cards'],
        ] as [Layout, string, string][]
      ).map(([l, ic, title]) =>
        h(
          'button',
          {
            class: `icon-btn${this.layout === l ? ' active' : ''}`,
            title,
            'aria-pressed': String(this.layout === l),
            on: {
              click: () => {
                this.layout = l;
                keep('cortex.chatsLayout', l);
                this.update();
              },
            },
          },
          icon(ic, 16)
        )
      )
    );
    const shown = all.filter((c) => inStatus(c, this.status)).sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
    this.groups.draw(shown.map((c) => c.id));
    if (!shown.length)
      return void clear(
        this.body,
        h(
          'p',
          { class: 'muted empty-line' },
          'No chats match.',
          h(
            'button',
            {
              class: 'link-btn',
              on: {
                click: () => {
                  this.project = this.groups.scope = undefined;
                  this.search.value = this.query = '';
                  this.status = 'all';
                  keep('cortex.chatsTab', 'all');
                  this.update();
                  this.search.focus();
                },
              },
            },
            'Clear filters'
          )
        )
      );
    const agentOf = (c: ConversationSummary) => state.agents.find((a) => a.id === c.agentId);
    const where = (c: ConversationSummary) => agentOf(c)?.name ?? (c.workdir ? c.workdir.split(/[\\/]/).pop() : '') ?? '';
    const archiveBtn = (c: ConversationSummary) =>
      h(
        'button',
        {
          class: 'icon-btn small',
          title: c.archived ? 'Restore from the archive' : 'Archive',
          on: {
            click: async (e: MouseEvent) => {
              e.stopPropagation();
              await api.updateConversation({ id: c.id, archived: !c.archived });
              state.conversations = await api.conversations();
              changed();
            },
          },
        },
        icon('archive', 15)
      );
    if (this.layout === 'cards') {
      clear(
        this.body,
        h(
          'div',
          { class: 'chat-cards' },
          shown.map((c) =>
            h(
              'div',
              { class: 'chat-card', 'data-chat-id': c.id, on: { click: () => navigate({ kind: 'chat', id: c.id }) } },
              h(
                'div',
                { class: 'chat-card-head' },
                this.groups.handle(c.id),
                c.unread ? h('span', { class: 'unread-dot' }) : null,
                c.pinned ? icon('pin', 13) : null,
                h('button', { class: 'grow run-title' }, c.title || 'Untitled'),
                this.groups.menu(c.id, c.projectId),
                archiveBtn(c)
              ),
              projectBadge(c.projectId),
              this.groups.badge(c.id),
              h('p', { class: 'chat-card-preview' }, c.confidential ? '' : c.preview || ''),
              h(
                'div',
                { class: 'chat-card-foot muted' },
                where(c) ? h('span', {}, where(c)) : null,
                c.tags.map((t) => h('span', { class: 'tag' }, `#${t}`)),
                h('span', { class: 'spacer' }),
                h('span', {}, timeLabel(c.updatedAt))
              )
            )
          )
        )
      );
      return;
    }
    clear(
      this.body,
      h(
        'div',
        { class: 'run-list' },
        shown.map((c) =>
          h(
            'div',
            { class: 'run-row', 'data-chat-id': c.id, on: { click: () => navigate({ kind: 'chat', id: c.id }) } },
            this.groups.handle(c.id),
            c.unread ? h('span', { class: 'unread-dot' }) : icon(c.taskId ? 'clock' : c.pinned ? 'pin' : 'chat', 15),
            h('button', { class: 'run-title grow' }, c.title || 'Untitled'),
            projectBadge(c.projectId),
            this.groups.badge(c.id),
            where(c) ? h('span', { class: 'muted' }, where(c)) : null,
            h('span', { class: 'muted' }, timeLabel(c.updatedAt)),
            this.groups.menu(c.id, c.projectId),
            archiveBtn(c)
          )
        )
      )
    );
  }
}
