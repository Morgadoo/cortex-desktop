/**
 * A project's settings dialog: what is not on its page (R4.1): name, icon, tone and whether new
 * chats see the project's other chats. The instructions and files are on the project's page
 * (`pages/project-home.ts`). Opened from the page's header and the sidebar row's menu.
 */
import { api } from '../core/api';
import { h } from '../ui/h';
import { modal } from '../ui/overlay';
import { changed, state } from '../core/state';
import { modalHeader } from '../ui/ui';

export function projectSettings(id: string) {
  const project = state.projects.find((p) => p.id === id);
  if (!project) return;
  return modal((close) => {
    const name = h('input', { class: 'input', value: project.name, 'aria-label': 'Name' });
    const projIcon = h('input', { class: 'input avatar-input', value: project.icon || '📁', maxlength: 4, 'aria-label': 'Icon' });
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
        icon: projIcon.value.trim(),
        tone: tone.value,
        shareMode: share.checked ? 'cards' : 'off',
      });
      close();
      changed();
    };
    return h(
      'div',
      { class: 'dialog-small wide' },
      modalHeader('Project settings', close, { flush: true }),
      h('div', { class: 'freq-row' }, h('div', { class: 'grow' }, h('label', { class: 'field-label' }, 'Name'), name), h('div', {}, h('label', { class: 'field-label' }, 'Icon'), projIcon)),
      h('label', { class: 'field-label' }, 'Tone'),
      tone,
      h('div', { class: 'setting-row' }, h('div', {}, h('strong', {}, 'Use other chats as context'), h('small', { class: 'muted' }, "New conversations see short summaries of this project's other conversations.")), share),
      h('div', { class: 'dialog-actions' }, h('button', { class: 'btn btn-secondary', on: { click: close } }, 'Cancel'), h('button', { class: 'btn btn-primary', on: { click: () => void save() } }, 'Save'))
    );
  });
}
