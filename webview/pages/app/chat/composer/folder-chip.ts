/** One folder the chat may read, as its chip in the message box. */
import { h } from '../../ui/h';
import { chip } from '../../ui/ui';

const folderName = (dir: string) => dir.split(/[\\/]/).filter(Boolean).pop() ?? dir;

/** What to call `dir` in a sentence: its name, as its chip does, or the whole path when another of `among` has the same name. */
export function folderLabel(dir: string, among: readonly string[]): string {
  const name = folderName(dir);
  return among.some((other) => other !== dir && folderName(other) === name) ? dir : name;
}

export function folderChip(dir: string, onRemove: () => void): HTMLElement {
  const name = folderName(dir);
  const card = chip({ icon: 'folder', label: name, onRemove });
  card.title = dir;
  // The chip's second part is its label: the folder's name stays as it is in every language.
  (card.childNodes[1] as HTMLElement).replaceChildren(h('span', { class: 'no-translate' }, name), h('small', { class: 'attachment-details' }, 'Read only'));
  return card;
}
