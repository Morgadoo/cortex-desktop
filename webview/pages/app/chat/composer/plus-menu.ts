/**
 * The + menu: attach, tools, connectors, image creation and the other options for the next
 * message. In simple mode it shows four entries and More… (`simple-mode.ts`).
 */
import { connectionName } from '../../core/connection-names';
import { api } from '../../core/api';
import { daysAgo } from '../../core/clock';
import { clear } from '../../ui/h';
import { popover, toast } from '../../ui/overlay';
import { editWorkflow, liveWorkflow, workflowsApi } from '../../pages/workflows';
import { CONNECTOR_ICONS } from '../tool-labels';
import { connectorsOff, newChatFolders, toolsOff, TOOL_GROUPS, setKnownConnectors } from '../send';
import { h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { projectIcon } from '../../ui/project-icon';
import { navigate, state } from '../../core/state';
import { skillSearchText } from '../../core/skill-lines';
import { openLibrary } from '../../core/library';
import { openConnections } from '../../core/connections';
import { button } from '../../ui/ui';
import { assignProject, assignmentLabel } from '../assignment';
import { grantFolder } from './pickers';
import { Composer } from './composer';
import { call, invoke } from '../../core/call';
import { showAdvanced } from '../../core/prefs';
import { type EntryId, moreOf, visible } from '../simple-mode';
import { plural } from '../../core/plural';
import { activity } from '../../ui/activity';

const methods = {
  /** Vibe's + menu: upload, then a flyout for each kind of context. */
  openPlusMenu(this: Composer, anchor: HTMLElement) {
    const flyout = h('div', { class: 'flyout' });
    const menu = h('div', { class: 'menu plus-menu' });
    let close: () => void = () => {};
    const done = (f: () => void) => () => {
      close();
      f();
    };
    const item = (ic: string, label: string, onClick: () => void) => h('button', { class: 'menu-item', on: { click: done(onClick), mouseenter: () => flyout.classList.remove('open') } }, icon(ic, 17), h('span', {}, label));
    const sub = (ic: string, label: string, fill: () => Promise<(HTMLElement | null)[]>) => {
      const row = h('button', { class: 'menu-item has-sub' }, icon(ic, 17), h('span', { class: 'grow' }, label), icon('chevronRight', 15));
      // Opened from the keyboard (→, Enter), the focus follows into the submenu.
      const show = async (focus = false) => {
        menu.querySelectorAll('.has-sub.active').forEach((el) => el.classList.remove('active'));
        row.classList.add('active');
        flyout.style.top = `${row.offsetTop - 6}px`;
        clear(flyout, h('div', { class: 'status-line' }, activity('loading')));
        flyout.classList.add('open');
        const content = await fill().catch((e) => [h('div', { class: 'empty-small' }, String(e))]);
        if (row.classList.contains('active')) {
          clear(flyout, content);
          // Long lists near the bottom of the window open upward, so they stay on screen.
          const r = flyout.getBoundingClientRect();
          const over = r.bottom - (window.innerHeight - 8);
          if (over > 0) flyout.style.top = `${row.offsetTop - 6 - Math.min(over, r.top - 8)}px`;
          if (focus && !flyout.contains(document.activeElement)) flyout.querySelector<HTMLElement>('button, input')?.focus();
        }
      };
      row.addEventListener('mouseenter', () => void show());
      // A click from the keyboard has no pointer, so `detail` is 0.
      row.addEventListener('click', (e) => void show(e.detail === 0));
      return row;
    };
    const entry = (ic: string | HTMLElement, label: string, hint: string | null, onClick: () => void, selected = false) =>
      h(
        'button',
        { class: `menu-item${selected ? ' selected' : ''}`, on: { click: done(onClick) } },
        typeof ic === 'string' ? icon(ic, 16) : ic,
        h('span', { class: 'grow ellipsis' }, label),
        hint ? h('small', { class: 'muted' }, hint) : null,
        selected ? icon('check', 14) : null
      );
    const heading = (text: string) => h('div', { class: 'menu-heading' }, text);
    const empty = (text: string) => h('div', { class: 'empty-small' }, text);
    const sep = () => h('div', { class: 'menu-sep' });

    const folders = async () => {
      const settings = await api.appSettings();
      // This chat's own folders first, then the ones every chat can read.
      const own = this.conversationId ? ((await api.conversation(this.conversationId).catch(() => null))?.folders ?? []) : newChatFolders();
      const roots = [...new Set([...own, ...settings.filesystem_allowed_roots])];
      return [
        heading('Folders this chat can read'),
        ...(roots.length
          ? roots.map((r: string) =>
              entry(
                'folder',
                r.split(/[\\/]/).pop() || r,
                null,
                () => {
                  this.folder = r;
                  this.renderChips();
                  this.renderBar();
                },
                this.folder === r
              )
            )
          : [empty('No folders yet.')]),
        sep(),
        entry('plus', 'Add a folder…', null, () => void grantFolder()),
      ];
    };
    const skills = async () => {
      const all = state.skills.length ? state.skills : await api.skills();
      const search = h('input', { class: 'input small', placeholder: 'Search' });
      const list = h('div', { class: 'flyout-list' });
      let tab: 'all' | 'user' | 'builtin' = 'all';
      const tabs = h('div', { class: 'mini-tabs' });
      const render = () => {
        clear(
          tabs,
          (['all', 'user', 'builtin'] as const).map((t) =>
            h(
              'button',
              {
                class: `mini-tab${tab === t ? ' active' : ''}`,
                on: {
                  click: () => {
                    tab = t;
                    render();
                  },
                },
              },
              t === 'all' ? 'All' : t === 'user' ? 'Mine' : 'Built-in'
            )
          )
        );
        const q = search.value.toLowerCase();
        const shown = all.filter((sk) => sk.enabled && (tab === 'all' || sk.origin === tab) && (!q || skillSearchText(sk).includes(q)));
        clear(
          list,
          shown.length
            ? shown.map((sk) =>
                entry('skill', sk.name, null, () => {
                  this.setText(`/${sk.name} ${this.textarea.value.replace(/^\/[a-z0-9-]+\s*/, '')}`);
                  this.focus();
                })
              )
            : empty('No matching skills.')
        );
      };
      search.addEventListener('input', render);
      render();
      const create = button({ variant: 'link', size: 'sm', icon: 'plus', label: 'New skill', onClick: done(() => openLibrary('skills')) });
      setTimeout(() => search.focus());
      return [h('div', { class: 'flyout-head' }, search, create), tabs, list];
    };
    const knowledge = async () => {
      const memories = await api.memories();
      const toggle = h('input', { type: 'checkbox', class: 'switch', checked: memories.enabled });
      toggle.addEventListener('change', () => void api.setMemoryEnabled(toggle.checked).then(() => toast(toggle.checked ? 'Knowledge is on.' : 'Knowledge is off for every chat.')));
      return [
        h('label', { class: 'menu-item static' }, icon('book', 16), h('span', { class: 'grow' }, 'Use knowledge'), toggle),
        h('div', { class: 'muted small flyout-note' }, plural(memories.items.length, { one: '{0} thing remembered', other: '{0} things remembered' })),
        sep(),
        entry('settings', 'Open Knowledge', null, () => openLibrary('memories')),
      ];
    };
    const tools = async () => [
      heading('Tools the assistant can use'),
      ...TOOL_GROUPS.map((g) => {
        const on = h('input', { type: 'checkbox', class: 'switch', checked: !g.names.every((n) => toolsOff.has(n)) });
        on.addEventListener('change', () => {
          for (const n of g.names) on.checked ? toolsOff.delete(n) : toolsOff.add(n);
          if (!on.checked && g.names.includes('generate_image')) this.setImage(null);
        });
        return h('label', { class: 'menu-item static', title: g.hint }, icon(g.icon, 16), h('span', { class: 'grow ellipsis' }, g.label), on);
      }),
      sep(),
      h('small', { class: 'menu-note muted' }, 'For the chats you send from here. Agents also have their own tools.'),
    ];
    const connectors = async () => {
      const manifests = (await api.connectors()).filter((m) => m.enabled && m.readiness.state === 'ready');
      setKnownConnectors(manifests.map((m) => m.id));
      const rows = manifests.map((m) => {
        const on = h('input', { type: 'checkbox', class: 'switch', checked: !connectorsOff.has(m.id) });
        on.addEventListener('change', () => (on.checked ? connectorsOff.delete(m.id) : connectorsOff.add(m.id)));
        return h('label', { class: 'menu-item static' }, icon(CONNECTOR_ICONS[m.id] ?? 'plug', 16), h('span', { class: 'grow ellipsis' }, connectionName(m)), on);
      });
      return [heading('Use in this chat'), ...(rows.length ? rows : [empty('No connections are ready.')]), sep(), entry('plug', 'Manage connections', null, () => openConnections())];
    };
    const projects = async () => {
      const chat = this.conversationId;
      const current = chat ? state.conversations.find((c) => c.id === chat)?.projectId : state.view.kind === 'home' ? state.view.projectId : null;
      const pick = (id: string | null) => () => {
        if (chat) void assignProject(chat, id);
        else navigate({ kind: 'home', projectId: id });
      };
      return [
        heading(chat ? assignmentLabel(current ?? null) : 'Start this chat in'),
        ...(state.projects.length ? state.projects.map((pr) => entry(projectIcon(pr.icon, 16), pr.name, null, pick(pr.id), current === pr.id)) : [empty('Create a project first.')]),
        current ? entry('close', chat ? 'Remove from project' : 'No project', null, pick(null)) : null,
      ];
    };
    const libraries = async () => {
      const libs = await invoke<{ id: string; name: string; documents: unknown[] }[]>('chat_list_libraries');
      return [
        heading('Search a library'),
        ...(libs.length
          ? libs.map((l) =>
              entry(
                'library',
                l.name,
                plural(l.documents.length, { one: '{0} doc', other: '{0} docs' }),
                () => {
                  this.library = l.name;
                  this.renderChips();
                  this.renderBar();
                },
                this.library === l.name
              )
            )
          : [empty('No libraries yet.')]),
        sep(),
        entry('settings', 'Manage libraries', null, () => openLibrary('files')),
      ];
    };
    // Another conversation as context, as Open WebUI's "Reference chats".
    const chats = async () => {
      const search = h('input', { class: 'input small', placeholder: 'Search chats' });
      const list = h('div', { class: 'flyout-list' });
      const render = () => {
        const q = search.value.toLowerCase();
        const shown = state.conversations.filter((c) => c.id !== this.conversationId && (!q || c.title.toLowerCase().includes(q))).slice(0, 12);
        clear(
          list,
          shown.length
            ? shown.map((c) =>
                entry('chat', c.title || 'Untitled', null, async () => {
                  try {
                    const text = await call<string>('chat_conversation_text', { id: c.id });
                    this.attachments.push({ name: `Chat: ${c.title || 'Untitled'}`, text, from: { chats: [c.id] } });
                    this.renderChips();
                    this.renderBar();
                  } catch {
                    // Already shown.
                  }
                })
              )
            : empty('No chat matches.')
        );
      };
      search.addEventListener('input', render);
      render();
      setTimeout(() => search.focus());
      return [heading('Add a chat as context'), h('div', { class: 'flyout-head' }, search), list];
    };
    // Files attached lately (LibreChat's recent files): attached again from what was read then.
    const recent = async () => {
      type Recent = { name: string; text: string; image?: { mediaType: string; data: string }; usedAt: string };
      const files = await invoke<Recent[]>('chat_recent_files');
      return [
        heading('Attach again'),
        ...(files.length
          ? files.map((f) =>
              entry(f.image ? 'eye' : 'file', f.name, daysAgo(f.usedAt), () => {
                this.attachments.push({ name: f.name, text: f.text, image: f.image, file: true });
                this.renderChips();
                this.renderBar();
                this.focus();
              })
            )
          : [empty('Files you attach show here.')]),
        files.length ? sep() : null,
        files.length ? entry('trash', 'Clear the list', null, () => void invoke('chat_forget_recent_file', { index: null }).then(() => toast('Recent files cleared.'))) : null,
      ];
    };
    const workflows = async () => {
      const all = await workflowsApi.list();
      return [
        heading('Run a workflow'),
        ...all.map((w) =>
          entry(
            'workflow',
            w.name,
            `${liveWorkflow(w).steps.length} steps${w.production ? ' · production' : ''}`,
            () => {
              this.workflow = w;
              this.renderChips();
              this.renderBar();
              this.focus();
            },
            this.workflow?.id === w.id
          )
        ),
        sep(),
        entry('plus', 'New workflow', null, () => editWorkflow(null, () => toast('Workflow saved.'))),
        entry('settings', 'Manage workflows', null, () => openLibrary('workflows')),
      ];
    };

    // Simple mode's switch for web search: the same per-composer switch as Tools ▸ Web search.
    const webSearch = () => {
      const names = TOOL_GROUPS[0]!.names;
      const on = h('input', { type: 'checkbox', class: 'switch', checked: !names.every((n) => toolsOff.has(n)) });
      on.addEventListener('change', () => {
        for (const n of names) on.checked ? toolsOff.delete(n) : toolsOff.add(n);
      });
      return h('label', { class: 'menu-item static', title: 'Search the web and cite sources', on: { mouseenter: () => flyout.classList.remove('open') } }, icon('globe', 17), h('span', { class: 'grow' }, 'Web search'), on);
    };
    const entries: Record<EntryId<'plus'>, () => (HTMLElement | null)[]> = {
      upload: () => [item('upload', 'Upload files', () => this.pickFiles())],
      recent: () => [sub('clock', 'Recent files', recent)],
      improve: () => [item('sparkle', 'Improve message (Ctrl+E)', () => void this.extendPrompt())],
      folders: () => [sub('folder', 'Folders', folders)],
      skills: () => [sub('skill', 'Skills', skills)],
      knowledge: () => [sub('book', 'Knowledge', knowledge)],
      connectors: () => [sub('plug', 'Connections', connectors)],
      projects: () => [sub('folder', 'Projects', projects)],
      libraries: () => [sub('library', 'Libraries', libraries)],
      workflows: () => [sub('workflow', 'Workflows', workflows)],
      chats: () => [sub('chat', 'Other chats', chats)],
      canvas: () => [
        item('file', 'Canvas', () => {
          this.useCanvas = true;
          this.renderChips();
          this.focus();
        }),
      ],
      image: () => [
        item('image', 'Create an image', () => {
          this.setImage(this.image ?? { shape: 'square', count: 1, template: null });
          this.focus();
        }),
      ],
      tools: () => [sub('tool', 'Tools', tools)],
      'web-search': () => [webSearch()],
      reset: () => [
        sep(),
        item('reset', 'Reset input', () => {
          this.setText('');
          this.attachments = [];
          this.folder = null;
          this.library = null;
          this.workflow = null;
          this.quote = null;
          this.useCanvas = false;
          this.setImage(null);
          this.renderChips();
          this.renderBar();
        }),
      ],
      // Simple mode: the rest of the menu, in place, until the menu closes.
      more: () => {
        const more = h('button', { class: 'menu-item more-entries', on: { mouseenter: () => flyout.classList.remove('open') } }, icon('more', 17), h('span', {}, 'More…'));
        more.addEventListener('click', () => {
          const pop = menu.closest<HTMLElement>('.popover');
          const before = pop?.getBoundingClientRect();
          const rest = moreOf('plus').flatMap((id) => entries[id]());
          more.replaceWith(...rest.filter((el): el is HTMLElement => el !== null));
          // The menu grew: one opened above the + grows upward, one below stays on screen.
          if (pop && before) {
            const after = pop.getBoundingClientRect();
            const above = before.bottom <= anchor.getBoundingClientRect().top + 1;
            const top = above ? before.bottom - after.height : Math.min(after.top, window.innerHeight - 8 - after.height);
            pop.style.top = `${Math.max(8, top)}px`;
          }
          rest.find((el) => el?.matches('button'))?.focus();
        });
        return [sep(), more];
      },
    };
    menu.append(
      ...visible('plus', showAdvanced.get())
        .flatMap((id) => entries[id]())
        .filter((el): el is HTMLElement => el !== null)
    );
    close = popover(anchor, h('div', { class: 'plus-wrap' }, menu, flyout), 'below', { focus: true });
  },
};

type Methods = typeof methods;

declare module './composer' {
  interface Composer extends Methods {}
}

Object.assign(Composer.prototype, methods);
