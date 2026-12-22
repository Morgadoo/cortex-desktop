/** The project's picker grant and the notes it currently contains. */
import { call, shown } from '../core/call';
import { clear, h } from '../ui/h';
import { button } from '../ui/ui';
import { openNote } from '../ui/note-source';
import type { PanelContext, ProjectPanel } from './project-panels';
import { notebookPanel } from './project-notebook';

export function projectNotes(project: string, attach: boolean | null) {
  return call<[string, string, string[]] | null>('chat_project_notes', { project, attach });
}

function explanation() {
  return h('p', { class: 'muted' }, 'Choose a folder to save notebook pages and history as Markdown files. Project agents can read matching glossary entries and rule findings from this folder. Detaching keeps all files.');
}

export function unattachedNotebook(ctx: PanelContext): ProjectPanel {
  const notebook = notebookPanel(ctx);
  const create = async () => {
    const data = await projectNotes(ctx.projectId, true);
    ctx.setAttached(!!data);
  };
  const el = h(
    'div',
    {},
    explanation(),
    button({
      label: 'Create the project vault',
      icon: 'folder',
      onClick: () => {
        if (!notebook.dirty?.()) void create().catch(shown);
      },
    }),
    notebook.el
  );
  return { ...notebook, el };
}

export function notesPanel(ctx: PanelContext): ProjectPanel {
  const project = ctx.projectId;
  const el = h('div', { class: 'project-work' });
  let notebook: ProjectPanel | undefined;
  let disposed = false;
  async function load(attach: boolean | null) {
    const data = await projectNotes(project, attach);
    if (disposed) return;
    ctx.setAttached(!!data);
    if (disposed) return;
    notebook?.dispose?.();
    notebook = undefined;
    ctx.setCount('notes', data?.[2].length ?? null);
    clear(el, explanation());
    if (!data) {
      el.append(button({ label: 'Choose folder', icon: 'folder', onClick: () => void load(true).catch(shown) }));
      return;
    }
    const [source, name, paths] = data;
    el.append(
      h(
        'div',
        { class: 'project-repository' },
        h('strong', { class: 'no-translate' }, name),
        button({
          label: 'Detach',
          onClick: () => {
            if (!notebook?.dirty?.()) void load(false).catch(shown);
          },
        })
      )
    );
    notebook = notebookPanel(ctx);
    el.append(notebook.el);
    for (const path of paths) el.append(h('button', { class: 'project-chat-row no-translate', on: { click: () => void openNote(project, source, path, 1).catch(shown) } }, path));
  }
  void load(null).catch(() => {
    if (!disposed) clear(el, button({ label: 'Detach', onClick: () => void load(false).catch(shown) }));
  });
  return {
    el,
    update: () => notebook?.update?.(),
    dirty: () => !!notebook?.dirty?.(),
    dispose: () => {
      disposed = true;
      notebook?.dispose?.();
    },
  };
}
