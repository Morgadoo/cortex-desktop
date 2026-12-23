/** The comments of a routine: notes for its next runs. */
import type { Task } from '../core/api';
import { call, invoke } from '../core/call';
import { dateTime } from '../core/locale';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal } from '../ui/overlay';
import { button, modalHeader } from '../ui/ui';

/** A routine's comments, which its next runs read; `onSaved` gets the routines after each change. */
export function openComments(t: Task, onSaved: (tasks: Task[]) => void) {
  void modal((close) => {
    const list = h('div', { class: 'hook-list' });
    const render = (task: Task) =>
      clear(
        list,
        task.comments?.length
          ? task.comments.map((c, i) =>
              h(
                'div',
                { class: 'hook-row' },
                h('div', { class: 'grow' }, h('div', {}, c.text), h('small', { class: 'muted' }, dateTime(c.at))),
                h(
                  'button',
                  {
                    class: 'icon-btn small',
                    title: 'Remove',
                    on: {
                      click: async () => {
                        const tasks = await invoke<Task[]>('chat_task_comment', { id: t.id, text: null, remove: i });
                        onSaved(tasks);
                        render(tasks.find((x) => x.id === t.id) ?? task);
                      },
                    },
                  },
                  icon('trash', 14)
                )
              )
            )
          : h('p', { class: 'muted' }, 'No comments yet.')
      );
    render(t);
    const input = h('textarea', { class: 'input textarea short', rows: 2, placeholder: 'e.g. “Skip sports news” or “From now on, also check the EU Parliament site.”' });
    const add = button({
      variant: 'primary',
      label: 'Add comment',
      onClick: async () => {
        try {
          const tasks = await call<Task[]>('chat_task_comment', { id: t.id, text: input.value, remove: null });
          onSaved(tasks);
          input.value = '';
          render(tasks.find((x) => x.id === t.id) ?? t);
        } catch {
          // Already shown.
        }
      },
    });
    return h(
      'div',
      { class: 'dialog-small' },
      modalHeader(`Comments on “${t.title}”`, close, { flush: true }),
      h('p', { class: 'muted' }, 'Every run gets these as notes to follow, newest last, so you can steer the routine without rewriting it.'),
      list,
      input,
      h('div', { class: 'dialog-actions' }, add)
    );
  });
}
