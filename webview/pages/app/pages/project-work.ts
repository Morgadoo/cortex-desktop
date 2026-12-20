/** Project views of the existing boards, agents, conversations and pending decisions. */
import { api, type Project } from '../core/api';
import { call, shown } from '../core/call';
import { daysAgo } from '../core/clock';
import type { TaskList, CodeTask } from '../core/generated/ipc';
import { projectChats, openProject, openProjectTask } from '../core/project-page';
import { ownerOf, projectLabel, projectRuns, type Resource } from '../core/project-owners';
import { changed, state, navigate } from '../core/state';
import { groups } from '../core/tasks';
import { activityOf, loadCodeTasks, taskBadge } from '../chat/code-status';
import { pickRepository } from '../chat/code-tasks';
import { openChanges } from '../chat/changes';
import { repositoryModel } from '../chat/project-execution';
import { clear, h } from '../ui/h';
import { confirmDialog } from '../ui/overlay';
import { button } from '../ui/ui';
import { projectRepository } from './project-repository';
import type { PanelContext, ProjectPanel } from './project-panels';
import { delegate, newRole } from './project-delegate';

async function assign(key: Resource, id: string, to: string | null) {
  const from = ownerOf(key, id);
  if (from && to && !(await confirmDialog('Move to another project?', [projectLabel(from), projectLabel(state.projects.find((p) => p.id === to))].join(' → '), 'Move', false))) return;
  const resource = key === 'repoIds' ? { repository: id } : { agent: id };
  state.projects = await call<Project[]>('chat_project_assign', { resource, from: from?.id ?? null, to });
  changed();
}
const row = (label: string, go: () => void) => h('button', { class: 'project-chat-row', type: 'button', on: { click: go } }, h('span', { class: 'project-chat-title' }, label));
const stop = (id: string) => button({ label: 'Stop', onClick: () => void api.cancel(id).catch(shown) });
function renderPanel(ctx: PanelContext, draw: (p: Project) => HTMLElement[]): ProjectPanel {
  const el = h('div', { class: 'project-work' });
  let last = '';
  const update = () => {
    const p = ctx.project();
    if (!p) return;
    const key = JSON.stringify([
      p,
      state.repos,
      state.models.map((m) => m.reference),
      state.agents.map((a) => [a.id, a.name, a.model, a.title]),
      state.conversations.map((c) => [c.id, c.updatedAt, c.archived, c.projectId, c.confidential, c.runStart]),
      state.approvals.map((a) => a.request_id),
      [...state.live].map(([id, run]) => [id, !!run.error]),
      state.codeTasks.map((t) => [t.id, t.updatedAt]),
      [...state.taskStatus],
    ]);
    if (last === key) return;
    last = key;
    clear(el, draw(p));
  };
  update();
  return { el, update };
}
export function codePanel(ctx: PanelContext) {
  return renderPanel(ctx, (p) => {
    const repos = state.repos.filter((r) => !p.repoIds.includes(r.id));
    const link = async (id: string | null) => {
      if (id) await assign('repoIds', id, p.id);
    };
    return [
      h(
        'div',
        { class: 'project-repository' },
        projectRepository(null, repos, link),
        button({
          label: 'Add a repository',
          onClick: () =>
            void pickRepository(async (repo) => {
              await loadCodeTasks();
              await link(repo.id);
            }),
        })
      ),
      ...p.repoIds.map((id) => {
        const r = state.repos.find((item) => item.id === id);
        const pref = repositoryModel(p.id, id);
        const saved = pref.get();
        const models = state.models.filter((m) => m.tools && !['auto', 'acp', 'agentcli'].includes(m.vendor));
        const model = h(
          'select',
          { class: 'input' },
          h('option', { value: '' }, 'Default'),
          saved && !models.some((m) => m.reference === saved) ? h('option', { value: saved, selected: true, disabled: true }, saved) : null,
          models.map((m) => h('option', { value: m.reference, selected: saved === m.reference }, m.name))
        );
        model.addEventListener('change', () => {
          if (!pref.set(model.value || null)) model.value = pref.get() ?? '';
        });
        return h(
          'div',
          { class: 'project-repository' },
          projectRepository(id, r ? [r] : [], () => assign('repoIds', id, null)),
          r ? h('details', {}, h('summary', {}, 'Advanced'), h('bdi', {}, r.path), h('label', {}, 'Model', model)) : null
        );
      }),
    ];
  });
}
export function agentsPanel(ctx: PanelContext) {
  return renderPanel(ctx, (p) => {
    const picker = h(
      'select',
      { class: 'input', 'aria-label': 'Add agent' },
      h('option', { value: '' }, 'Add agent'),
      state.agents.filter((a) => !p.agentIds.includes(a.id)).map((a) => h('option', { value: a.id }, a.name))
    );
    picker.addEventListener('change', () => {
      if (picker.value) void assign('agentIds', picker.value, p.id).catch(shown);
      picker.value = '';
    });
    return [
      h('div', { class: 'project-repository' }, picker, button({ label: 'New agent', onClick: () => newRole(p, (id) => assign('agentIds', id, p.id)) })),
      ...p.agentIds.map((id) => {
        const a = state.agents.find((item) => item.id === id);
        return h(
          'div',
          { class: 'project-repository' },
          a ? button({ label: a.name, onClick: () => navigate({ kind: 'agent', id }) }) : h('span', {}, 'Agent not found'),
          a ? button({ label: 'Delegate', onClick: () => void delegate(p, a) }) : null,
          button({ label: 'Detach', onClick: () => void assign('agentIds', id, null).catch(shown) })
        );
      }),
      ...projectRuns(p, state.conversations).map((c) => row(c.confidential ? 'Confidential chat' : c.title, () => navigate({ kind: 'chat', id: c.id }))),
    ];
  });
}

function codeRow(t: CodeTask, review: boolean) {
  const chat = t.conversations.find((id) => state.live.has(id)) ?? t.conversations[0];
  const repo = state.repos.find((r) => r.id === t.repoId);
  const title = state.conversations.some((c) => c.codeTaskId === t.id && c.confidential) ? 'Confidential chat' : t.title;
  return h(
    'div',
    { class: 'project-repository' },
    row([repo?.name, title].filter(Boolean).join(' → '), () => {
      if (chat) {
        if (review) openChanges(chat, title);
        else navigate({ kind: 'chat', id: chat });
      }
    }),
    taskBadge(t),
    chat && review ? button({ label: 'View changes', onClick: () => openChanges(chat, title) }) : null,
    chat && state.live.has(chat) ? stop(chat) : null
  );
}
export function overviewPanel(ctx: PanelContext): ProjectPanel {
  const el = h('div', { class: 'project-work' });
  let list: TaskList | undefined,
    stamp = -1,
    disposed = false;
  const draw = (p: Project) => {
    const chats = projectChats(state.conversations, p.id);
    const runs = projectRuns(p, state.conversations);
    const mine = state.codeTasks.filter((t) => p.repoIds.includes(t.repoId) && !state.conversations.some((c) => c.codeTaskId === t.id && c.runStart?.attribution && c.runStart.attribution.projectId !== p.id));
    const kind = (t: CodeTask) => activityOf(t, state.taskStatus).kind;
    const tasks = list ? groups(list) : null;
    const toTasks = () => openProject(p.id, 'tasks');
    const show = (label: string, items: HTMLElement[], all?: () => void) => {
      if (!items.length) return [];
      const section = h('section', {}, h('h2', {}, label), items.slice(0, 3));
      if (items.length > 3) {
        const more = button({
          label: 'View all',
          onClick:
            all ??
            (() => {
              more.remove();
              section.append(...items.slice(3));
            }),
        });
        section.append(more);
      }
      return [section];
    };
    const chatRow = (c: (typeof chats)[number]): HTMLElement => row(c.confidential ? 'Confidential chat' : c.title || 'New chat', () => navigate({ kind: 'chat', id: c.id }));
    const open = tasks?.open.sort((a, b) => Number(b.id === list?.next) - Number(a.id === list?.next) || (a.due ?? '9999').localeCompare(b.due ?? '9999') || b.changedAt.localeCompare(a.changedAt)) ?? [];
    const activity = [...runs.filter((c) => !c.codeTaskId), ...chats.filter((c) => !c.agentId && !c.codeTaskId)]
      .map((c) => ({ at: c.updatedAt, item: chatRow(c) }))
      .concat(mine.filter((t) => t.lastRun).map((t) => ({ at: t.updatedAt, item: codeRow(t, t.state === 'active') })));
    const sections = [
      ...show('Needs you', [
        ...[...new Set([...runs, ...chats])].filter((c) => !c.codeTaskId && state.approvals.some((a) => a.conversation_id === c.id)).map(chatRow),
        ...mine.filter((t) => kind(t) === 'needsYou').map((t) => codeRow(t, false)),
        ...(tasks?.proposed ?? []).map((t) => row(t.title, toTasks)),
        ...mine.filter((t) => kind(t) === 'toReview').map((t) => codeRow(t, true)),
      ]),
      ...show(
        'Open tasks',
        open.map((t) => row(t.title, () => openProjectTask(p.id, t.id))),
        toTasks
      ),
      ...show(
        'Agents at work',
        [
          ...mine.filter((t) => ['running', 'queued'].includes(kind(t))).map((t) => codeRow(t, false)),
          ...runs.filter((c) => !c.codeTaskId && state.live.has(c.id) && !state.live.get(c.id)?.error).map((c) => h('div', { class: 'project-repository' }, chatRow(c), stop(c.id))),
        ],
        () => openProject(p.id, 'agents')
      ),
      ...show('Recent chats', chats.map(chatRow), () => openProject(p.id, 'chats')),
      ...show(
        'Activity',
        activity.sort((a, b) => b.at.localeCompare(a.at)).map((a) => h('div', { class: 'project-repository' }, h('small', {}, daysAgo(a.at)), a.item))
      ),
    ];
    return sections.length ? sections : [button({ label: 'Start a chat', onClick: ctx.newChat }), button({ label: 'Create task', onClick: toTasks })];
  };
  let panel = renderPanel(ctx, draw);
  el.append(panel.el);
  const update = () => {
    const next = state.tasks.get(ctx.projectId) ?? 0;
    panel.update?.();
    if (next === stamp) return;
    stamp = next;
    void api.projectTasks(ctx.projectId).then(
      (result) => {
        if (disposed || stamp !== next) return;
        list = result;
        ctx.setCount('tasks', groups(result).open.length);
        panel = renderPanel(ctx, draw);
        clear(el, panel.el);
      },
      () => {
        if (!disposed && stamp === next) stamp = -1;
      }
    );
  };
  update();
  return {
    el,
    update,
    dispose: () => {
      disposed = true;
    },
  };
}
