/**
 * A project's settings dialog: what is not on its page (R4.1): name, icon, tone, whether the
 * project is active, paused or finished (R4.9), and whether new chats see the project's other
 * chats. With advanced options on, also whether projects open at their notebook. The instructions and files are on the project's page
 * (`pages/project-home.ts`). Opened from the page's header and the sidebar row's menu.
 */
import { api, type ProjectState } from '../core/api';
import { openProject } from '../core/project-page';
import { reported } from '../core/call';
import { iconPicker } from '../ui/project-icon';
import { refusalText } from '../core/tasks';
import { projectOpensAtNotebook, showAdvanced } from '../core/prefs';
import { h } from '../ui/h';
import { modal } from '../ui/overlay';
import { changed, state } from '../core/state';
import { modalHeader } from '../ui/ui';

/** The states a project can be in, as the dialog and the Projects page name them. */
export const PROJECT_STATES: readonly { id: ProjectState; label: string }[] = [
  { id: 'active', label: 'Active' },
  { id: 'paused', label: 'Paused' },
  { id: 'done', label: 'Concluded' },
];

export async function projectSettings(id: string) {
  const project = state.projects.find((p) => p.id === id);
  if (!project) return;
  // The state lives with the project's tasks (design D1 of `project-tasks`).
  const was: ProjectState = await api.projectTasks(id).then(
    (l) => l.state,
    () => 'active' as const
  );
  return modal((close) => {
    const status = h(
      'select',
      { class: 'input', 'aria-label': 'State' },
      PROJECT_STATES.map((s) => h('option', { value: s.id, selected: s.id === was }, s.label))
    );
    const opensAt = h('input', { type: 'checkbox', class: 'switch', checked: projectOpensAtNotebook.get(), 'aria-label': 'Open projects at the notebook' });
    const name = h('input', { class: 'input', value: project.name, 'aria-label': 'Name' });
    let selected = project.icon;
    const projIcon = iconPicker(selected, (next) => (selected = next));
    const tone = h(
      'select',
      { class: 'input', 'aria-label': 'Tone' },
      [
        ['', 'Same as my instructions'],
        ['formal', 'Polite'],
        ['casual', 'Casual'],
        ['empathetic', 'Empathetic'],
        ['objective', 'Objective'],
        ['concise', 'Concise'],
        ['witty', 'Witty'],
        ['motivational', 'Motivational'],
        ['reflective', 'Reflective'],
      ].map(([v, l]) => h('option', { value: v, selected: project.tone === v }, l))
    );
    const share = h('input', { type: 'checkbox', class: 'switch', checked: project.shareMode !== 'off', 'aria-label': 'Use other chats as context' });
    const save = async () => {
      // The project as it is now: the page may have saved new instructions while this was open.
      const current = state.projects.find((p) => p.id === id) ?? project;
      state.projects = await api.saveProject({
        ...current,
        name: name.value.trim() || current.name,
        icon: selected,
        tone: tone.value,
        shareMode: share.checked ? 'cards' : 'off',
      });
      if (status.value !== was) await reported(api.setProjectState(id, status.value as ProjectState), refusalText).catch(() => undefined);
      projectOpensAtNotebook.set(opensAt.checked);
      close();
      changed();
    };
    return h(
      'div',
      { class: 'dialog-small wide' },
      modalHeader('Project settings', close, { flush: true }),
      h('div', { class: 'freq-row' }, h('div', { class: 'grow' }, h('label', { class: 'field-label' }, 'Name'), name), h('div', {}, h('label', { class: 'field-label' }, 'Icon'), projIcon)),
      h('label', { class: 'field-label' }, 'State'),
      status,
      h('label', { class: 'field-label' }, 'Tone'),
      tone,
      h('div', { class: 'setting-row' }, h('div', {}, h('strong', {}, 'Use other chats as context'), h('small', { class: 'muted' }, "New chats see short summaries of this project's other chats.")), share),
      showAdvanced.get()
        ? h(
            'button',
            {
              class: 'btn btn-secondary',
              on: {
                click: () => {
                  close();
                  openProject(id, 'code');
                },
              },
            },
            'Add a repository'
          )
        : null,
      showAdvanced.get()
        ? h(
            'div',
            { class: 'setting-row' },
            h('div', {}, h('strong', {}, 'Open projects at the notebook'), h('small', { class: 'muted' }, 'Every project opens at its Notebook tab instead of its overview. Applies on this computer.')),
            opensAt
          )
        : null,
      h('div', { class: 'dialog-actions' }, h('button', { class: 'btn btn-secondary', on: { click: close } }, 'Cancel'), h('button', { class: 'btn btn-primary', on: { click: () => void save() } }, 'Save'))
    );
  });
}
