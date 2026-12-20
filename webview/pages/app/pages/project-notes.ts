/** The project's picker grant and the notes it currently contains. */
import { call, shown } from '../core/call';
import { clear, h } from '../ui/h';
import { button } from '../ui/ui';
import { openNote } from '../ui/note-source';
import type { PanelContext, ProjectPanel } from './project-panels';

export function notesPanel(ctx: PanelContext): ProjectPanel {
  const project = ctx.projectId;
  const el = h('div', { class: 'project-work' });
  async function load(attach: boolean | null) {
    const data = await call<[string, string, string[]] | null>('chat_project_notes', { project, attach });
    ctx.setCount('notes', data?.[2].length ?? null);
    clear(el, h('p', { class: 'muted' }, 'Attach a notes folder to search it in this project. Detaching keeps all files.'));
    if (!data) {
      el.append(button({ label: 'Choose folder', icon: 'folder', onClick: () => void load(true).catch(shown) }));
      return;
    }
    const [source, name, paths] = data;
    el.append(h('div', { class: 'project-repository' }, h('strong', { class: 'no-translate' }, name), button({ label: 'Detach', onClick: () => void load(false).catch(shown) })));
    for (const path of paths) el.append(h('button', { class: 'project-chat-row no-translate', on: { click: () => void openNote(project, source, path, 1).catch(shown) } }, path));
  }
  void load(null).catch(shown);
  return { el };
}
