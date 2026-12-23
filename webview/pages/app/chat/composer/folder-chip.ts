/** One folder the chat may read, as its chip in the message box. */
import { h } from '../../ui/h';
import { chip } from '../../ui/ui';

export function folderChip(dir: string, onRemove: () => void): HTMLElement {
  const name = dir.split(/[\\/]/).filter(Boolean).pop() ?? dir;
  const card = chip({ icon: 'folder', label: name, onRemove });
  card.title = dir;
  // The chip's second part is its label: the folder's name stays as it is in every language.
  (card.childNodes[1] as HTMLElement).replaceChildren(h('span', { class: 'no-translate' }, name), h('small', { class: 'attachment-details' }, 'Read only'));
  return card;
}
