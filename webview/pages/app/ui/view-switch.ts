/** Layout choices stay independent in the local profile. */
import { choice } from '../core/prefs';
import { h } from './h';
import { iconButton } from './ui';
const modes = { list: ['list', 'List'], cards: ['grid', 'Cards'], board: ['columns', 'Kanban'] } as const;
export function viewSwitch<T extends keyof typeof modes>(key: string, options: readonly [T, ...T[]], target: HTMLElement, draw: () => void) {
  const pref = choice(key, options, options[0]);
  const group = h('div', { class: 'view-switch', role: 'group', 'aria-label': 'View' });
  const select = (value: T) => {
    target.dataset.layout = value;
    for (const button of group.querySelectorAll('button')) button.setAttribute('aria-pressed', String(button.value === value));
  };
  for (const value of options) {
    const [icon, title] = modes[value];
    const button = iconButton({
      icon,
      title,
      onClick: () => {
        pref.set(value);
        select(value);
        draw();
      },
    });
    button.value = value;
    group.append(button);
  }
  select(pref.get());
  return group;
}
