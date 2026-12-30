/** One folder of the chat, as its chip in the message box: read only, or one the person lets it change. */
import { h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { popover } from '../../ui/overlay';
import { chip } from '../../ui/ui';

const folderName = (dir: string) => dir.split(/[\\/]/).filter(Boolean).pop() ?? dir;

/** What to call `dir` in a sentence: its name, as its chip does, or the whole path when another of `among` has the same name. */
export function folderLabel(dir: string, among: readonly string[]): string {
  const name = folderName(dir);
  return among.some((other) => other !== dir && folderName(other) === name) ? dir : name;
}

/** What the person can do about a folder that the chat may change. */
export interface CanChange {
  points: () => void;
  readOnly: () => void;
}

function accessButton(can: CanChange): HTMLElement {
  let close = () => {};
  const item = (ic: string, label: string, run: () => void) => h('button', { class: 'menu-item', on: { click: () => (close(), run()) } }, icon(ic, 16), h('span', {}, label));
  const button = h('button', { type: 'button', class: 'link-btn attachment-details folder-access', 'aria-haspopup': 'menu' }, 'Can change', icon('chevron', 12));
  button.addEventListener('click', () => {
    close = popover(button, h('div', { class: 'menu' }, item('clock', 'Restore points', can.points), item('eye', 'Make read only', can.readOnly)), 'above', { focus: true });
  });
  return button;
}

export function folderChip(dir: string, onRemove: () => void, can?: CanChange): HTMLElement {
  const name = folderName(dir);
  const card = chip({ icon: 'folder', label: name, onRemove });
  card.title = dir;
  // The chip's second part is its label: the folder's name stays as it is in every language.
  (card.childNodes[1] as HTMLElement).replaceChildren(h('span', { class: 'no-translate' }, name), can ? accessButton(can) : h('small', { class: 'attachment-details' }, 'Read only'));
  return card;
}
