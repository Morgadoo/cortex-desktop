import { api } from '../../core/api';
import { invoke } from '../../core/call';
import { saveFile } from '../../core/files';
import { navigate } from '../../core/state';
import { h } from '../../ui/h';
import { openNote } from '../../ui/note-source';
import { modal } from '../../ui/overlay';
import { button, modalHeader } from '../../ui/ui';
import { eventFile } from '../../../../shared/calendar-event';
import type { scheduleFields } from './action-fields';

// Calendar Connections expose read-only ICS sources. Save an event for import instead of posting to them.
export function calendarForm(fields: ReturnType<typeof scheduleFields>) {
  return modal((close) => {
    const title = h('input', { class: 'input', value: fields.title, required: true });
    const date = h('input', { class: 'input', type: 'date', value: fields.date, required: true });
    const time = h('input', { class: 'input', type: 'time', value: fields.time, required: true });
    const save = button({
      variant: 'primary',
      label: 'Save calendar file',
      onClick: () => {
        if (!title.reportValidity() || !date.reportValidity() || !time.reportValidity()) return;
        const data = eventFile(title.value, date.value, time.value);
        close();
        void saveFile('event.ics', new Blob([data], { type: 'text/calendar' }));
      },
    });
    return h('div', { class: 'dialog-small' }, modalHeader('Calendar event', close), h('label', {}, 'Title', title), h('label', {}, 'Date', date), h('label', {}, 'Time', time), h('div', { class: 'dialog-actions' }, save));
  });
}

export async function searchLocal(query: string) {
  const [chats, notes] = await Promise.all([api.search(query), invoke<[string, string, number, string][]>('chat_vault_search', { query })]);
  await modal((close) => {
    const result = (label: string, open: () => void) =>
      h(
        'button',
        {
          class: 'menu-item no-translate',
          on: {
            click: () => {
              close();
              open();
            },
          },
        },
        label
      );
    return h(
      'div',
      { class: 'dialog-small' },
      modalHeader('Search chats and notes', close),
      h('strong', { class: 'no-translate' }, query),
      h('h3', {}, 'Chats'),
      chats.length ? chats.slice(0, 10).map((hit) => result(hit.title, () => navigate({ kind: 'chat', id: hit.id }))) : 'Nothing found.',
      h('h3', {}, 'Notes'),
      notes.length ? notes.map(([source, path, line, hash]) => result(path, () => void openNote(null, source, path, line, hash))) : 'Nothing found.'
    );
  });
}
