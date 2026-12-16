/**
 * What the project page's tabs show (R4.1, design D5 of `project-page`): the project's chats, the
 * facts that apply only in it, its reference files, and the Notebook and Decisions tabs, which say
 * plainly that the project has none yet. Each is a panel `pages/project-home.ts` mounts; R4.3,
 * R4.4 and R4.6 replace the Notebook, Decisions and Files panels with their own.
 */
import { api, type Memories, type Memory, type Project } from '../core/api';
import { call, reported, shown } from '../core/call';
import { daysAgo } from '../core/clock';
import { openLibrary } from '../core/library';
import { projectChats, projectMemories, type ProjectTab } from '../core/project-page';
import { navigate, state } from '../core/state';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { toast } from '../ui/overlay';
import { button, emptyState, iconButton } from '../ui/ui';

/** What a tab's content is: its element, and what it does when the app's state changes or it closes. */
export interface ProjectPanel {
  readonly el: HTMLElement;
  update?(): void;
  dispose?(): void;
}

/** What the page gives a panel. */
export interface PanelContext {
  readonly projectId: string;
  project(): Project | undefined;
  /** The count the panel's tab shows; `null` shows none. */
  setCount(tab: ProjectTab, n: number | null): void;
  /** A new chat in the project, with the message box focused. */
  newChat(): void;
}

const newChatButton = (ctx: PanelContext) => button({ variant: 'primary', icon: 'plus', label: 'New chat', onClick: () => ctx.newChat() });

// ---------------------------------------------------------------------------------------------
// Notebook and Decisions: nothing yet, and nothing promised

export function notebookPanel(): ProjectPanel {
  return { el: emptyState('book', 'No notebook yet', 'This project does not have a notebook yet. Write what every chat should know in the instructions above.') };
}

export function decisionsPanel(): ProjectPanel {
  return { el: emptyState('check', 'No decisions recorded', "Cortex does not keep a list of this project's decisions yet. Write the ones every chat must follow in the instructions above.") };
}

// ---------------------------------------------------------------------------------------------
// Chats

export function chatsCount(ctx: PanelContext): number {
  return projectChats(state.conversations, ctx.projectId).length;
}

export function chatsPanel(ctx: PanelContext): ProjectPanel {
  const el = h('div', { class: 'project-chats' });
  let drawn = '';
  const render = () => {
    const chats = projectChats(state.conversations, ctx.projectId);
    const key = JSON.stringify(chats.map((c) => [c.id, c.title, c.updatedAt, c.unread, c.preview]));
    if (key === drawn) return;
    drawn = key;
    ctx.setCount('chats', chats.length);
    if (!chats.length) {
      clear(el, emptyState('chat', 'No chats yet', "Chats you start here share this project's instructions and files.", newChatButton(ctx)));
      return;
    }
    clear(
      el,
      h(
        'ul',
        { class: 'project-chat-list', 'aria-label': 'Chats in this project' },
        chats.map((c) =>
          h(
            'li',
            {},
            h(
              'button',
              { type: 'button', class: 'project-chat-row', 'data-chat-id': c.id, on: { click: () => navigate({ kind: 'chat', id: c.id }) } },
              icon('chat', 16),
              h('span', { class: 'project-chat-main' }, h('span', { class: 'project-chat-title' }, c.title || 'New chat'), c.preview ? h('span', { class: 'project-chat-preview muted' }, c.preview) : null),
              c.unread ? h('span', { class: 'unread-dot', title: 'Unread' }) : null,
              h('small', { class: 'muted project-chat-when' }, daysAgo(c.updatedAt))
            )
          )
        )
      )
    );
  };
  render();
  return { el, update: render };
}

// ---------------------------------------------------------------------------------------------
// Memories: the facts that apply only in this project

export async function memoriesCount(ctx: PanelContext): Promise<number> {
  return projectMemories((await api.memories()).items, ctx.projectId).length;
}

export function memoriesPanel(ctx: PanelContext): ProjectPanel {
  const el = h('div', { class: 'project-memories' });
  let memories: Memories | null = null;
  const set = (m: Memories) => {
    memories = m;
    render();
  };
  const input = h('input', { class: 'input', placeholder: 'Add a fact for this project, e.g. “We travel in May”', 'aria-label': 'A fact for this project' });
  const add = async () => {
    if (!input.value.trim()) return;
    try {
      set(await reported(api.addMemory(input.value, ctx.projectId)));
      input.value = '';
      input.focus();
    } catch {
      // Already shown.
    }
  };
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') void add();
  });
  const adder = h('div', { class: 'memory-add' }, input, button({ variant: 'primary', label: 'Add', onClick: () => void add() }));
  const list = h('div', { class: 'memory-list' });

  const row = (item: Memory): HTMLElement => {
    const text = h('div', { class: 'memory-text' }, item.text);
    const edit = iconButton({
      icon: 'edit',
      title: 'Edit',
      size: 'sm',
      onClick: () => {
        const field = h('input', { class: 'input small', value: item.text, 'aria-label': 'Edit the fact' });
        let done = false;
        const commit = async () => {
          if (done) return;
          done = true;
          if (field.value.trim() === item.text) return render();
          try {
            set(await reported(api.updateMemory(item.id, field.value)));
          } catch {
            render();
          }
        };
        field.addEventListener('keydown', (e) => {
          if (e.key === 'Enter') void commit();
          if (e.key === 'Escape') {
            done = true;
            render();
          }
        });
        field.addEventListener('blur', () => void commit());
        text.replaceWith(field);
        field.focus();
      },
    });
    const remove = iconButton({ icon: 'trash', title: 'Delete', size: 'sm', onClick: () => void api.deleteMemory(item.id).then(set).catch(shown) });
    const source =
      item.conversation && state.conversations.some((c) => c.id === item.conversation)
        ? iconButton({ icon: 'chat', title: 'Open the chat it came from', size: 'sm', onClick: () => navigate({ kind: 'chat', id: item.conversation! }) })
        : null;
    return h('div', { class: 'memory-row' }, h('span', { title: item.source === 'assistant' ? 'Saved by the assistant' : 'Added by you' }, icon(item.source === 'assistant' ? 'sparkle' : 'user', 16)), text, source, edit, remove);
  };

  function render() {
    if (!memories) {
      clear(el, h('p', { class: 'muted' }, 'Loading…'));
      return;
    }
    const facts = projectMemories(memories.items, ctx.projectId);
    ctx.setCount('memories', facts.length);
    const off = memories.enabled
      ? null
      : h(
          'div',
          { class: 'project-note', role: 'note' },
          icon('brain', 16),
          h('span', { class: 'grow' }, 'Memory is off, so chats do not use these facts. You can turn it on in Library → Memories.'),
          button({ variant: 'secondary', size: 'sm', label: 'Open Memories', onClick: () => openLibrary('memories') })
        );
    clear(list, facts.map(row));
    clear(
      el,
      h('p', { class: 'muted project-intro' }, 'Facts that apply only in the chats of this project. The assistant saves them as you chat here; you can add, edit and delete them.'),
      off,
      adder,
      facts.length ? list : emptyState('brain', 'No facts for this project yet', 'Tell the assistant something to remember in a chat here, or add a fact above.')
    );
  }

  render();
  void api
    .memories()
    .then(set)
    .catch(() => clear(el, emptyState('brain', 'The facts could not be read', 'Try again in a moment.')));
  return { el };
}

// ---------------------------------------------------------------------------------------------
// Files: the project's reference files (R4.6 adds its artifacts)

interface ProjectLibrary {
  id: string;
  documents: { id: string; name: string }[];
}

/** The project's library, read only when it has one: looking never creates it. */
async function readLibrary(project: Project | undefined): Promise<ProjectLibrary | null> {
  if (!project?.libraryId) return null;
  return call<ProjectLibrary>('chat_project_library', { projectId: project.id });
}

export async function filesCount(ctx: PanelContext): Promise<number> {
  return (await readLibrary(ctx.project()))?.documents.length ?? 0;
}

export function filesPanel(ctx: PanelContext): ProjectPanel {
  const el = h('div', { class: 'project-files' });
  const list = h('div', { class: 'doc-list' });
  const addFiles = button({
    variant: 'secondary',
    icon: 'upload',
    label: 'Add files',
    onClick: async () => {
      try {
        // Gets the project's library, or makes it now that a file is coming.
        const lib = await call<ProjectLibrary>('chat_project_library', { projectId: ctx.projectId });
        const result = await call<{ errors: string[] } | null>('chat_add_documents', { id: lib.id });
        if (result?.errors.length) toast(result.errors.join(' '), 'error');
        // The project now names its library.
        state.projects = await api.projects();
        await load();
      } catch {
        shown();
      }
    },
  });
  const draw = (lib: ProjectLibrary | null) => {
    const docs = lib?.documents ?? [];
    ctx.setCount('files', docs.length);
    clear(
      list,
      docs.length
        ? docs.map((d) => h('div', { class: 'doc-row compact' }, icon('file', 15), h('span', { class: 'doc-name' }, d.name)))
        : emptyState('files', 'No files yet', 'Files you add here are read by every chat in this project when they need them.', addFiles)
    );
    clear(el, h('div', { class: 'project-panel-head' }, h('p', { class: 'muted project-intro grow' }, 'Reference files every chat in this project can read.'), docs.length ? addFiles : null), list);
  };
  const load = async () => {
    try {
      draw(await readLibrary(ctx.project()));
    } catch {
      draw(null);
    }
  };
  void load();
  return { el };
}
