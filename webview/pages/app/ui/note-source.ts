/** Read the cited source without replacing an open Notes editor or its unsaved draft. */
import { call } from '../core/call';
import { h } from './h';
import { modal, toast } from './overlay';
import { modalHeader } from './ui';

export async function openNote(project: string | null, source: string, path: string, line: number, hash: string | null = null) {
  const text = await call<string | null>('chat_vault_citation', { project, source, path, hash });
  if (text == null) return toast('Could not resolve this link.');
  const lines = text.split(/\r?\n/);
  const at = Math.max(0, Math.min(line - 1, lines.length - 1));
  const mark = h('mark', {}, lines[at] ?? '');
  const body = h('pre', { class: 'no-translate' }, lines.slice(0, at).join('\n'), at ? '\n' : '', mark, '\n', lines.slice(at + 1).join('\n'));
  body.style.whiteSpace = 'pre-wrap';
  body.style.overflowWrap = 'anywhere';
  await modal((close) => {
    requestAnimationFrame(() => mark.scrollIntoView({ block: 'center' }));
    return h('div', {}, modalHeader(path, close), body);
  }, true);
}
