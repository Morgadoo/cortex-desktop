/**
 * An agent's own setup at a glance, as in Vibe: Instructions, Context (its files), Memory (its
 * notebook) and Routines, each one click from editing; then what belongs to its machine (its web
 * sign-ins, its files and packages), grouped under "Machine", the canon's one name for the
 * agent's computer (package naming-and-ia; the mechanisms stay apart for now). Shown on the
 * agent's page, where the rows join the Machine card, and on its new-chat page.
 */
import { api, type Agent } from '../core/api';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, modal, toast } from '../ui/overlay';
import { timeLabel } from '../core/clock';
import { changed, state } from '../core/state';
import { editTask } from './tasks';
import { button, modalHeader } from '../ui/ui';
import { call, invoke, reported, shown } from '../core/call';
import { plural } from '../core/plural';

interface Doc {
  id: string;
  name: string;
  addedAt?: string;
}
interface Library {
  id: string;
  name: string;
  documents: Doc[];
}

async function saveAgent(next: Agent) {
  state.agents = await api.saveAgent(next);
  changed();
}

function editInstructions(agent: Agent, done: () => void) {
  void modal((close) => {
    const area = h('textarea', { class: 'input textarea', rows: 14, placeholder: `Who ${agent.name} is, how it works, what good output looks like, and what it must never do.` });
    area.value = agent.instructions;
    const save = button({
      variant: 'primary',
      label: 'Save',
      onClick: async () => {
        try {
          await reported(saveAgent({ ...agent, instructions: area.value.trim() }));
          toast('Instructions saved.');
          close();
          done();
        } catch {
          // Already shown.
        }
      },
    });
    setTimeout(() => area.focus());
    return h('div', { class: 'dialog-small wide' }, modalHeader(`${agent.name}’s instructions`, close, { flush: true }), area, h('div', { class: 'dialog-actions' }, h('span', { class: 'spacer' }), save));
  });
}

/** The agent's own files: a library made for it on first use, searched before it answers. */
async function filesLibrary(agent: Agent): Promise<Library> {
  return invoke<Library>('chat_agent_files', { id: agent.id });
}

function viewFiles(agent: Agent, done: () => void) {
  void modal((close) => {
    const list = h('div', { class: 'upload-list' }, h('p', { class: 'muted small' }, 'Loading…'));
    let library: Library | null = null;
    const render = () => {
      const docs = library?.documents ?? [];
      clear(
        list,
        docs.length
          ? docs.map((d) =>
              h(
                'div',
                { class: 'upload-row' },
                icon('file', 15),
                h('div', { class: 'grow' }, h('div', { class: 'upload-name' }, d.name), d.addedAt ? h('small', { class: 'muted' }, timeLabel(d.addedAt)) : null),
                h(
                  'button',
                  {
                    class: 'icon-btn small',
                    title: 'Remove',
                    on: {
                      click: async () => {
                        library = await invoke<Library>('chat_delete_document', { libraryId: library!.id, documentId: d.id });
                        render();
                        done();
                      },
                    },
                  },
                  icon('trash', 14)
                )
              )
            )
          : h('p', { class: 'muted small' }, `No files yet. Add documents ${agent.name} should know: it searches them before answering and cites what it uses.`)
      );
    };
    // Making the library gives it to the agent, so the agent list is read again.
    void filesLibrary(agent)
      .then(async (l) => {
        library = l;
        render();
        state.agents = await api.agents();
        changed();
        done();
      })
      .catch((e) => clear(list, h('p', { class: 'error-text' }, String(e))));
    const add = button({
      variant: 'primary',
      icon: 'plus',
      label: 'Add files',
      onClick: async () => {
        try {
          const lib = library ?? (await reported(filesLibrary(agent)));
          add.disabled = true;
          await call('chat_add_documents', { id: lib.id }).finally(() => {
            add.disabled = false;
          });
          library = await reported(filesLibrary(agent));
          render();
          done();
        } catch {
          // Already shown.
        }
      },
    });
    return h('div', { class: 'dialog-small wide' }, modalHeader(`${agent.name}’s context`, close, { flush: true }), list, h('div', { class: 'dialog-actions' }, h('span', { class: 'spacer' }), add));
  });
}

function viewMemory(agent: Agent) {
  void modal((close) => {
    const area = h('textarea', { class: 'input textarea mono notebook-area', rows: 14, placeholder: 'Empty. The agent writes here what it learns: preferences, decisions, open threads.' });
    void api
      .agentNotebook(agent.id)
      .then((t) => {
        area.value = t;
      })
      .catch(() => undefined);
    const save = button({
      variant: 'primary',
      label: 'Save',
      onClick: async () => {
        try {
          await reported(api.saveAgentNotebook(agent.id, area.value));
          toast('Memory saved.');
          close();
        } catch {
          // Already shown.
        }
      },
    });
    return h(
      'div',
      { class: 'dialog-small wide' },
      modalHeader(`${agent.name}’s memory`, close, { flush: true }),
      h('p', { class: 'muted' }, `${agent.name} reads this at the start of every chat and run, and adds to it when it learns something worth keeping. You can edit it too.`),
      area,
      h('div', { class: 'dialog-actions' }, h('span', { class: 'spacer' }), save)
    );
  });
}

/** Forgets the files and packages the agent's code kept. */
async function resetEnv(agent: Agent) {
  if (!(await confirmDialog(`Clear ${agent.name}'s files and packages?`, 'Its files and installed packages are removed; its chats stay.', 'Clear'))) return;
  await call('chat_reset_agent_env', { id: agent.id }).then(() => toast(`${agent.name} starts again with no files or packages.`), shown);
}

/** The agent's own browser profile: sign it in to sites, or forget its session. */
function browserSession(agent: Agent) {
  void modal((close) => {
    const url = h('input', { class: 'input', dir: 'ltr', placeholder: 'https://… (the site to sign in to)' });
    const open = button({
      variant: 'primary',
      icon: 'globe',
      label: 'Open the browser',
      onClick: async () => {
        try {
          await call('chat_agent_browser', { agentId: agent.id, url: url.value.trim() || null, clear: false });
          toast(`Sign in there, then close the window. ${agent.name} uses those logins when it opens pages.`);
          close();
        } catch {
          // Already shown.
        }
      },
    });
    const forget = button({
      variant: 'subtle',
      label: 'Forget its logins',
      onClick: async () => {
        try {
          await call('chat_agent_browser', { agentId: agent.id, url: null, clear: true });
          toast(`${agent.name}'s web sign-ins are forgotten.`);
          close();
        } catch {
          // Already shown.
        }
      },
    });
    url.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') open.click();
    });
    setTimeout(() => url.focus());
    return h(
      'div',
      { class: 'dialog-small' },
      modalHeader(`${agent.name}’s browser`, close, { flush: true }),
      h(
        'p',
        { class: 'muted' },
        `${agent.name} opens pages in your Chrome, Chromium, Edge or Brave with a profile of its own, so its cookies and logins stay apart from yours and from other agents'. Open it to sign in to the sites it should use.`
      ),
      url,
      h('div', { class: 'dialog-actions' }, forget, h('span', { class: 'spacer' }), open)
    );
  });
}

/** One row of the panel: an icon, a label, a detail and the action it opens. */
function panelRow(ic: string, label: string, detail: string, action: string, onClick: () => void): HTMLElement {
  return h(
    'button',
    { class: 'agent-panel-row', on: { click: onClick } },
    icon(ic, 18),
    h('span', { class: 'agent-panel-label' }, label),
    detail ? h('span', { class: 'agent-panel-detail' }, detail) : null,
    h('span', { class: 'spacer' }),
    h('span', { class: 'agent-panel-action' }, action)
  );
}

/** The machine's rows: the sites the agent signed in to, and the files and packages its code keeps. */
export function agentMachineRows(agentId: string): HTMLElement {
  const el = h('div', { class: 'agent-panel agent-machine-rows' });
  const agent = state.agents.find((a) => a.id === agentId);
  if (!agent) return el;
  el.append(
    panelRow('globe', 'Web sign-ins', 'the sites it signed in to', 'Sign in', () => void browserSession(agent)),
    panelRow('terminal', 'Files and packages', agent.codeNetwork ? 'kept across its chats · online' : 'kept across its chats', 'Clear', () => void resetEnv(agent))
  );
  return el;
}

/**
 * The rows for `agent`; refreshes itself after a change. `machineRows: false` when the page draws
 * them inside the Machine card instead (`agentMachineRows`).
 */
export function agentPanel(agentId: string, { machineRows = true }: { machineRows?: boolean } = {}): HTMLElement {
  const el = h('div', { class: 'agent-panel' });
  const render = async () => {
    const agent = state.agents.find((a) => a.id === agentId);
    if (!agent) return void clear(el);
    const [files, notebook, routines] = await Promise.all([
      invoke<Library[]>('chat_list_libraries')
        .then((ls) => ls.filter((l) => agent.libraries?.includes(l.id)).reduce((n, l) => n + l.documents.length, 0))
        .catch(() => 0),
      api.agentNotebook(agent.id).catch(() => ''),
      invoke<{ agentId?: string | null; enabled: boolean }[]>('chat_list_tasks')
        .then((t) => t.filter((x) => x.agentId === agent.id).length)
        .catch(() => 0),
    ]);
    const again = () => void render();
    clear(
      el,
      panelRow('edit', 'Instructions', agent.instructions.trim() ? plural(agent.instructions.trim().split(/\s+/).length, { one: '{0} word', other: '{0} words' }) : '', agent.instructions.trim() ? 'Edit' : 'Add', () =>
        editInstructions(agent, again)
      ),
      panelRow('files', 'Context', files ? plural(files, { one: '{0} file', other: '{0} files' }) : '', files ? 'View' : 'Add', () => viewFiles(agent, again)),
      panelRow('brain', 'Memory', notebook.trim() ? `${notebook.trim().split('\n').filter(Boolean).length} notes` : '', 'View', () => viewMemory(agent)),
      panelRow(
        'clock',
        'Routines',
        routines ? plural(routines, { one: '{0} routine', other: '{0} routines' }) : '',
        'Add',
        () =>
          void editTask(
            null,
            () => {
              again();
              changed();
            },
            { agentId: agent.id }
          )
      ),
      machineRows ? h('div', { class: 'section-title agent-panel-group' }, 'Machine') : null,
      machineRows ? agentMachineRows(agent.id) : null
    );
  };
  void render();
  return el;
}
