/** Project header, scoped sections and keyboard navigation. */
import { api, type Project, type ProjectState } from '../core/api';
import { reported } from '../core/call';
import { loadCodeTasks } from '../chat/code-status';
import { codeVisible, codeSessionCount } from '../core/pillars';
import { programmer, showAdvanced } from '../core/prefs';
import { switcher } from '../ui/project-switcher';
import { projectLabel } from '../core/project-owners';
import { confirmDialog } from '../ui/overlay';
import { newProject } from './projects';
import { defaultTab, nextTab, openProject, PROJECT_TABS, projectTab, type ProjectTab } from '../core/project-page';
import { openLibrary } from '../core/library';
import { changed, navigate, state } from '../core/state';
import { composer } from '../chat/composer/index';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { iconPicker } from '../ui/project-icon';
import { badge, button, emptyState, iconButton } from '../ui/ui';
import { PROJECT_STATES, projectSettings } from './project-settings';
import { overviewPanel, codePanel, agentsPanel } from './project-work';
import { projectAgents } from './project-agents';
import { filesCount, filesPanel } from './project-files';
import { notesPanel, projectNotes, unattachedNotebook } from './project-notes';
import { decisionsCount, decisionsPanel } from './project-decisions';
import { tasksCount, tasksPanel } from './project-tasks';
import { ActivityDays } from './activity-days';
import { chatsCount, chatsPanel, memoriesCount, memoriesPanel, type PanelContext, type ProjectPanel } from './project-panels';

/** What each tab shows. The Notebook is R4.3's, the Decisions R4.4's, Files R4.6's and Tasks R4.9's. */
const PANELS: Record<ProjectTab, (ctx: PanelContext) => ProjectPanel> = {
  overview: overviewPanel,
  code: codePanel,
  agents: agentsPanel,
  tasks: tasksPanel,
  notebook: unattachedNotebook,
  decisions: decisionsPanel,
  files: filesPanel,
  notes: notesPanel,
  chats: chatsPanel,
  memories: memoriesPanel,
};

/** The counts the tab row shows before a tab is opened, read once when the page opens. */
const COUNTS: Partial<Record<ProjectTab, (ctx: PanelContext) => Promise<number | null> | number | null>> = {
  tasks: tasksCount,
  decisions: decisionsCount,
  chats: chatsCount,
  memories: memoriesCount,
  files: filesCount,
};

export class ProjectHome {
  readonly el = h('div', { class: 'page project-page' });
  readonly key: string;
  private head = h('header', { class: 'project-head' });
  private tabRow = h('div', { class: 'project-tabs', role: 'tablist', 'aria-label': 'Project sections' });
  private panelEl = h('div', { class: 'project-panel', role: 'tabpanel', tabindex: '0', id: 'project-panel' });
  private panel: ProjectPanel | null = null;
  private tab: ProjectTab | null = null;
  private counts: Partial<Record<ProjectTab, number>> = {};
  private attached = false;
  private grantChanged = false;
  /** The instructions' text while they are being edited; null when they are not. */
  private draft: string | null = null;
  /** What the header and the tab row were drawn from, so a redraw for something else leaves them. */
  private drawnHead = '';
  private drawnTabs = '';
  /** Whether the project is active, paused or finished (R4.9), read with its tasks. */
  private status: ProjectState = 'active';
  private statusFor: number | null = null;
  private readonly ctx: PanelContext;
  private activity = h('details', { class: 'project-activity' }, h('summary', {}, 'Activity'));
  private days: ActivityDays | null = null;
  private activityView = state.view;

  constructor(private readonly id: string) {
    this.key = `project:${id}`;
    this.ctx = {
      projectId: id,
      setAttached: (attached) => {
        this.grantChanged = true;
        if (this.attached === attached) return;
        this.attached = attached;
        if (this.tab) this.update();
      },
      project: () => this.project(),
      setCount: (tab, n) => {
        if (n === null) delete this.counts[tab];
        else this.counts[tab] = n;
        this.renderTabs();
      },
      newChat: () => this.newChat(),
    };
    this.tabRow.addEventListener('keydown', this.onTabKey);
    this.activity.addEventListener('toggle', () => {
      if (!this.activity.open) {
        this.days?.dispose();
        this.days?.el.remove();
        this.days = null;
      } else if (this.el.isConnected && !this.days) {
        this.days = new ActivityDays(this.id);
        this.activity.append(this.days.el);
      }
    });
    this.el.append(this.head, this.activity, this.tabRow, this.panelEl);
    if (state.view.kind === 'project' && state.view.activityDay) this.activity.open = true;
    this.update();
    void projectNotes(id, null).then(
      (data) => {
        if (!this.grantChanged) this.ctx.setAttached(!!data);
      },
      () => undefined
    );
    void this.loadCounts();
    void loadCodeTasks();
  }

  private project(): Project | undefined {
    return state.projects.find((p) => p.id === this.id);
  }

  /** The tab in the view, or the default one. */
  private wantedTab(): ProjectTab {
    const v = state.view;
    return projectTab((v.kind === 'project' && v.tab) || defaultTab(), this.attached);
  }

  update() {
    const project = this.project();
    if (!project) {
      // Deleted elsewhere (another window, sync): nothing to show but the way back.
      this.dispose();
      this.drawnHead = '';
      clear(
        this.el,
        emptyState(
          'folder',
          'This project no longer exists',
          'It was deleted. Its chats are still in your history, outside any project.',
          button({ variant: 'primary', label: 'Open Projects', onClick: () => navigate({ kind: 'page', page: 'projects' }) })
        )
      );
      return;
    }
    if (!this.el.contains(this.head)) clear(this.el, this.head, this.activity, this.tabRow, this.panelEl);
    const view = state.view;
    if (view.kind === 'project' && view !== this.activityView) {
      this.activityView = view;
      if (view.taskId || view.activityDay) {
        this.dispose();
        this.activity.open = Boolean(view.activityDay);
      }
    }
    if (this.activity.open) this.days?.update();
    this.readStatus();
    this.counts.chats = chatsCount(this.ctx);
    this.renderHead(project);
    const tab = this.wantedTab();
    if (tab !== this.tab) {
      this.panel?.dispose?.();
      this.tab = tab;
      this.panel = PANELS[tab](this.ctx);
      clear(this.panelEl, this.panel.el);
      this.panelEl.setAttribute('aria-labelledby', tabId(tab));
    } else this.panel?.update?.();
    this.renderTabs();
  }

  dispose() {
    this.days?.dispose();
    this.days?.el.remove();
    this.days = null;
    this.panel?.dispose?.();
    this.panel = null;
    this.tab = null;
  }

  /** Reads the project's state again when its task list changed. */
  private readStatus() {
    const stamp = state.tasks.get(this.id) ?? 0;
    if (stamp === this.statusFor) return;
    this.statusFor = stamp;
    void api.projectTasks(this.id).then(
      (list) => {
        if (this.statusFor !== stamp || !this.tab || list.state === this.status) return;
        this.status = list.state;
        this.update();
      },
      () => undefined
    );
  }

  private async loadCounts() {
    await Promise.all(
      Object.entries(COUNTS).map(async ([tab, count]) => {
        const n = await Promise.resolve(count(this.ctx)).catch(() => null);
        // An open panel reports its own count, which is newer.
        if (n !== null && tab !== this.tab) this.counts[tab as ProjectTab] = n;
      })
    );
    this.renderTabs();
  }

  private newChat() {
    navigate({ kind: 'home', projectId: this.id });
    composer.setText('');
    setTimeout(() => composer.focus());
  }

  // -------------------------------------------------------------------------------------------
  // Header: name, actions, instructions

  private renderHead(project: Project) {
    const repos = state.repos.map(({ id, name }) => ({ id, name }));
    const key = JSON.stringify([project.name, project.icon, project.instructions, this.draft !== null, this.status, project.repoIds, repos]);
    if (key === this.drawnHead) return;
    this.drawnHead = key;
    const title = h(
      'div',
      { class: 'project-title' },
      iconPicker(project.icon, async (icon) => {
        const current = state.projects.find((p) => p.id === this.id);
        if (!current) return;
        try {
          state.projects = await reported(api.saveProject({ ...current, icon }));
        } catch {
          this.drawnHead = '';
        }
        changed();
      }),
      h(
        'h1',
        {},
        switcher(
          projectLabel(project),
          (id) => void this.switchTo(() => (id ? openProject(id) : navigate({ kind: 'page', page: 'projects' }))),
          () => void this.switchTo(() => void newProject())
        )
      ),
      // Said only when it is not the usual: a paused or finished project.
      this.status !== 'active' ? badge(PROJECT_STATES.find((s) => s.id === this.status)!.label) : null,
      h(
        'div',
        { class: 'page-actions' },
        // The Library narrowed to this project (R4.8): its facts, files, instructions and artifacts beside the rest.
        iconButton({ icon: 'library', title: 'View in Library', onClick: () => openLibrary('all', this.id) }),
        button({ variant: 'secondary', label: 'Agents', onClick: () => void projectAgents(this.id) }),
        iconButton({ icon: 'settings', title: 'Project settings', onClick: () => void projectSettings(this.id) }),
        button({ variant: 'primary', icon: 'plus', label: 'New chat', onClick: () => this.newChat() })
      )
    );
    clear(this.head, title, this.instructions(project));
  }

  private async switchTo(go: () => void) {
    if ((this.draft !== null || this.panel?.dirty?.()) && !(await confirmDialog('Discard unsaved changes?', 'Your changes will be lost.', 'Discard'))) return;
    go();
  }

  private instructions(project: Project): HTMLElement {
    const heading = h('h2', { class: 'project-instructions-heading', id: 'project-instructions-heading' }, 'Instructions');
    const section = (...children: (HTMLElement | null)[]) => h('section', { class: 'project-instructions', 'aria-labelledby': 'project-instructions-heading' }, ...children);
    if (this.draft !== null) {
      const text = h('textarea', { class: 'input textarea', rows: 6, 'aria-labelledby': 'project-instructions-heading', placeholder: 'Context and rules for every chat in this project' });
      text.value = this.draft;
      text.addEventListener('input', () => (this.draft = text.value));
      const cancel = () => {
        this.draft = null;
        this.drawnHead = '';
        this.update();
        this.head.querySelector<HTMLElement>('.project-instructions button')?.focus();
      };
      const save = async () => {
        const current = this.project();
        if (!current) return;
        try {
          state.projects = await reported(api.saveProject({ ...current, instructions: text.value }));
        } catch {
          return; // Already shown; the draft stays.
        }
        this.draft = null;
        this.drawnHead = '';
        changed();
        this.head.querySelector<HTMLElement>('.project-instructions button')?.focus();
      };
      text.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
          e.preventDefault();
          cancel();
        } else if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
          e.preventDefault();
          void save();
        }
      });
      setTimeout(() => text.focus());
      return section(
        h('div', { class: 'project-instructions-top' }, heading),
        text,
        h('div', { class: 'project-instructions-actions' }, button({ variant: 'secondary', label: 'Cancel', onClick: cancel }), button({ variant: 'primary', label: 'Save', onClick: () => void save() }))
      );
    }
    const edit = (label: string) => button({ variant: 'secondary', icon: 'edit', label, onClick: () => this.startEdit() });
    if (!project.instructions.trim()) {
      return section(
        h('div', { class: 'project-instructions-top' }, heading),
        h('p', { class: 'muted project-instructions-empty' }, 'No instructions yet. Say what every chat in this project should know: the goal, who it is for, the rules to follow.'),
        h('div', { class: 'project-instructions-actions start' }, edit('Add instructions'))
      );
    }
    return section(h('div', { class: 'project-instructions-top' }, heading, edit('Edit')), h('p', { class: 'project-instructions-text' }, project.instructions));
  }

  private startEdit() {
    this.draft = this.project()?.instructions ?? '';
    this.update();
  }

  // -------------------------------------------------------------------------------------------
  // Tabs

  private renderTabs() {
    const selected = this.tab ?? this.wantedTab();
    const showCode = selected === 'code' || !!this.project()?.repoIds.length || codeVisible({ advanced: showAdvanced.get(), programmer: programmer.get(), codeSessions: codeSessionCount(state.conversations) });
    const key = JSON.stringify([selected, this.counts, showCode, this.attached]);
    if (key === this.drawnTabs) return;
    this.drawnTabs = key;
    // The row is drawn anew: the tab the keyboard was on keeps the focus.
    const focused = this.tabRow.contains(document.activeElement) ? (document.activeElement as HTMLElement).dataset.tab : undefined;
    clear(
      this.tabRow,
      PROJECT_TABS.filter((t) => projectTab(t.id, this.attached) === t.id && (t.id !== 'code' || showCode)).map((t) => {
        const active = t.id === selected;
        const count = this.counts[t.id];
        return h(
          'button',
          {
            type: 'button',
            role: 'tab',
            id: tabId(t.id),
            class: `tab${active ? ' active' : ''}`,
            'aria-selected': String(active),
            'aria-controls': 'project-panel',
            tabindex: active ? '0' : '-1',
            'data-tab': t.id,
            on: { click: () => !active && openProject(this.id, t.id) },
          },
          icon(t.icon, 15),
          h('span', {}, t.label),
          count !== undefined ? h('span', { class: 'tab-count' }, String(count)) : null
        );
      })
    );
    if (focused) this.tabRow.querySelector<HTMLElement>(`[data-tab="${focused}"]`)?.focus();
  }

  /** ←/→ (wrapping), Home and End move the focus along the tabs; Enter or Space opens one. */
  private onTabKey = (e: KeyboardEvent) => {
    const tabs = [...this.tabRow.querySelectorAll<HTMLElement>('[role=tab]')];
    const at = tabs.indexOf(document.activeElement as HTMLElement);
    if (at < 0) return;
    const next = nextTab(e.key, at, tabs.length);
    if (next === null) return;
    e.preventDefault();
    tabs[next]?.focus();
  };
}

function tabId(tab: ProjectTab): string {
  return `project-tab-${tab}`;
}
