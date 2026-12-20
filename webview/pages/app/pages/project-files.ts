/**
 * The project page's Files tab (R4.6, report 09 §9.1 and §6.3, report 10 §6.2; design D2 to D5 of
 * `project-files-artifacts`): three sections.
 *
 * - **Artifacts**: the gallery itself (`canvas/gallery.ts`), scoped to the project and embedded:
 *   the same cards, miniatures, list view and actions, and the artifact panel beside them. Above
 *   it, the plain-text copy: off, an offer to save the artifacts in a folder of the user's choice
 *   (after a confirmation that the copy is not encrypted); on, where the copy is, that it is
 *   plain text, Change folder and Turn off. Cortex never deletes files there.
 * - **Reference files**: the project's library documents and "Add files", as R4.1 had them.
 * - **Sources**: the folders, libraries and links the project draws on (`Project.sources`), which
 *   no chat reads; added and removed here.
 */
import { api, type Project } from '../core/api';
import { call, invoke, reported, shown } from '../core/call';
import { sentence, translate } from '../core/i18n';
import { artifactProject, openLibrary } from '../core/library';
import { plural } from '../core/plural';
import { newSource, parseLink, SOURCE_ICONS, sourceLabel, type ProjectSource, type ProjectSourceKind, withSource } from '../core/project-sources';
import type { FolderChoice, FolderRefusal, GalleryItem, ProjectFolder } from '../core/generated/ipc';
import { changed, state } from '../core/state';
import { GalleryPage } from '../canvas/gallery';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, popover, toast } from '../ui/overlay';
import { button, emptyState, iconButton } from '../ui/ui';
import type { PanelContext, ProjectPanel } from './project-panels';
import { useWith } from './agent-files';

interface ProjectLibrary {
  id: string;
  documents: { id: string; name: string }[];
}

/** The project's library, read only when it has one: looking never creates it. */
async function readLibrary(project: Project | undefined): Promise<ProjectLibrary | null> {
  if (!project?.libraryId) return null;
  return call<ProjectLibrary>('chat_project_library', { projectId: project.id });
}

/** The tab's count before it is opened: the project's artifacts plus its reference files. */
export async function filesCount(ctx: PanelContext): Promise<number> {
  const [docs, artifacts] = await Promise.all([
    readLibrary(ctx.project())
      .then((lib) => lib?.documents.length ?? 0)
      .catch(() => 0),
    invoke<GalleryItem[]>('chat_gallery')
      .then((items) => items.filter((i) => artifactProject(i, state.conversations) === ctx.projectId).length)
      .catch(() => 0),
  ]);
  return docs + artifacts;
}

const REFUSALS: Record<FolderRefusal, string> = {
  notFolder: 'That is not a folder. Choose another one.',
  insideData: 'That folder is inside Cortex’s own data folder. Choose another one.',
  git: 'That folder is inside a .git folder. Choose the repository’s own folder instead.',
  noProject: 'This project no longer exists.',
};

const section = (id: string, title: string, ...children: (HTMLElement | null)[]) => h('section', { class: 'project-files-section', 'aria-labelledby': id }, h('h2', { class: 'project-section-heading', id }, title), ...children);

export function filesPanel(ctx: PanelContext): ProjectPanel {
  let artifacts = 0;
  let documents = 0;
  const report = () => ctx.setCount('files', artifacts + documents);
  const gallery = new GalleryPage(() => {}, ctx.projectId, {
    embedded: true,
    onCount: (n) => {
      artifacts = n;
      report();
    },
  });
  const copy = copyRow(ctx, () => void gallery.reload());
  const references = referenceFiles(ctx, (n) => {
    documents = n;
    report();
  });
  const sources = sourcesSection(ctx);
  const el = h(
    'div',
    { class: 'project-files' },
    section('project-files-artifacts', 'Artifacts', copy.el, gallery.el),
    section('project-files-references', 'Reference files', references),
    section('project-files-sources', 'Sources', sources.el)
  );
  return {
    el,
    update: () => {
      gallery.update();
      sources.update();
    },
    dispose: () => gallery.dispose(),
  };
}

// ---------------------------------------------------------------------------------------------
// The plain-text copy

function copyRow(ctx: PanelContext, copied: () => void): { el: HTMLElement } {
  const el = h('div', { class: 'project-copy' });
  let folder: ProjectFolder | null = null;

  const choose = async () => {
    const ok = await confirmDialog(
      'Save a plain-text copy?',
      [
        'Cortex will keep a copy of this project’s artifacts in the folder you choose, as ordinary files: Markdown, Mermaid, CSV, HTML and their exports. You can read them outside Cortex or keep them in git.',
        'The copy is not encrypted: anyone who can open the folder can read it. Cortex updates it whenever an artifact changes and never deletes files there.',
      ],
      'Choose a folder',
      false
    );
    if (!ok) return;
    let choice: FolderChoice;
    try {
      choice = await call<FolderChoice>('chat_choose_project_folder', { projectId: ctx.projectId });
    } catch {
      return;
    }
    if (choice.kind === 'cancelled') return;
    if (choice.kind === 'refused') {
      toast(REFUSALS[choice.reason], 'error');
      return;
    }
    if (choice.failed) toast(plural(choice.failed, { one: '{0} artifact could not be copied.', other: '{0} artifacts could not be copied.' }), 'error');
    else toast(plural(choice.copied, { one: '{0} artifact copied to the folder.', other: '{0} artifacts copied to the folder.' }));
    await load();
    copied();
  };

  const stop = async () => {
    const ok = await confirmDialog('Stop the plain-text copy?', 'Cortex stops writing to the folder. The files already there stay; delete them yourself if you no longer want them.', 'Turn off', false);
    if (!ok) return;
    try {
      await call('chat_stop_project_folder', { projectId: ctx.projectId });
    } catch {
      return;
    }
    await load();
    copied();
  };

  const render = () => {
    if (!folder) {
      clear(
        el,
        h('p', { class: 'muted project-intro grow' }, 'Keep a plain-text copy of these artifacts in a folder of your choice, to read them outside Cortex or keep them in git.'),
        button({ variant: 'secondary', icon: 'folder', label: 'Save in a folder of my choice', onClick: () => void choose() })
      );
      el.classList.remove('on');
      return;
    }
    el.classList.add('on');
    clear(
      el,
      h(
        'div',
        { class: 'project-note project-copy-note', role: 'note' },
        icon('eye', 16),
        h(
          'span',
          { class: 'grow' },
          h('span', {}, ...sentence('A plain-text copy of these artifacts is kept in {0}.', h('code', { class: 'project-copy-path no-translate', title: folder.path }, folder.path))),
          ' ',
          h('span', {}, 'It is not encrypted. Files edited there are replaced when the artifact changes.')
        ),
        h(
          'span',
          { class: 'project-copy-actions' },
          button({ variant: 'secondary', size: 'sm', label: 'Change folder', onClick: () => void choose() }),
          button({ variant: 'secondary', size: 'sm', label: 'Turn off', onClick: () => void stop() })
        )
      )
    );
  };

  const load = async () => {
    try {
      folder = await invoke<ProjectFolder | null>('chat_project_folder', { projectId: ctx.projectId });
    } catch {
      folder = null;
    }
    render();
  };
  render();
  void load();
  return { el };
}

// ---------------------------------------------------------------------------------------------
// Reference files

function referenceFiles(ctx: PanelContext, count: (n: number) => void): HTMLElement {
  const el = h('div', { class: 'project-references' });
  const list = h('div', { class: 'doc-list' });
  const addFiles = button({
    variant: 'secondary',
    icon: 'upload',
    label: 'Add files',
    onClick: async () => {
      try {
        // Gets the project's library, or makes it now that a file is coming.
        const lib = await call<ProjectLibrary>('chat_project_library', { projectId: ctx.projectId });
        const result = await call<{ errors: string[] } | null>('chat_add_documents', { id: lib.id });
        if (result?.errors.length) toast(result.errors.map((e) => translate(e) ?? e).join(' '), 'error');
        // The project now names its library.
        state.projects = await api.projects();
        await load();
      } catch {
        shown();
      }
    },
  });
  const draw = (lib: ProjectLibrary | null) => {
    const docs = lib?.documents ?? [];
    count(docs.length);
    clear(
      list,
      lib && docs.length
        ? docs.map((d) => h('div', { class: 'doc-row compact' }, icon('file', 15), h('span', { class: 'doc-name' }, d.name), useWith(lib.id, d)))
        : emptyState('files', 'No files yet', 'Files you add here are read by every chat in this project when they need them.', addFiles)
    );
    clear(el, h('div', { class: 'project-panel-head' }, h('p', { class: 'muted project-intro grow' }, 'Reference files every chat in this project can read.'), docs.length ? addFiles : null), list);
  };
  const load = async () => {
    try {
      draw(await readLibrary(ctx.project()));
    } catch {
      draw(null);
    }
  };
  void load();
  return el;
}

// ---------------------------------------------------------------------------------------------
// Sources

interface Library {
  id: string;
  name: string;
}

function sourcesSection(ctx: PanelContext): { el: HTMLElement; update(): void } {
  const el = h('div', { class: 'project-sources' });
  let libraries: Library[] = [];
  let adding = false;
  let drawn = '';

  const save = async (sources: ProjectSource[]): Promise<boolean> => {
    const project = ctx.project();
    if (!project) return false;
    try {
      state.projects = await reported(api.saveProject({ ...project, sources }));
    } catch {
      return false;
    }
    changed();
    return true;
  };

  const add = async (kind: ProjectSourceKind, target: string) => {
    const next = withSource(ctx.project()?.sources ?? [], newSource(kind, target));
    if (!next) {
      toast('That source is already in the project.');
      return;
    }
    await save(next);
  };

  const remove = (source: ProjectSource) => {
    const sources = (ctx.project()?.sources ?? []).filter((s) => !(s.kind === source.kind && s.target === source.target));
    void save(sources);
  };

  const addFolder = async () => {
    try {
      const path = await call<string | null>('chat_pick_source_folder');
      if (path) await add('folder', path);
    } catch {
      shown();
    }
  };

  const libraryMenu = (anchor: HTMLElement) => {
    const listed = new Set((ctx.project()?.sources ?? []).filter((s) => s.kind === 'library').map((s) => s.target));
    const choices = libraries.filter((l) => !listed.has(l.id));
    const close = popover(
      anchor,
      h(
        'div',
        { class: 'menu' },
        choices.length
          ? choices.map((l) =>
              h(
                'button',
                {
                  class: 'menu-item',
                  on: {
                    click: () => {
                      close();
                      void add('library', l.id);
                    },
                  },
                },
                icon('library', 16),
                h('span', { class: 'no-translate' }, l.name)
              )
            )
          : h('p', { class: 'muted menu-note' }, 'Every library is already a source.')
      ),
      'below',
      { focus: true }
    );
  };

  const addMenu = (anchor: HTMLElement) => {
    const entry = (ic: string, label: string, run: () => void) =>
      h(
        'button',
        {
          class: 'menu-item',
          on: {
            click: () => {
              close();
              run();
            },
          },
        },
        icon(ic, 16),
        h('span', {}, label)
      );
    const close = popover(
      anchor,
      h(
        'div',
        { class: 'menu' },
        entry('folder', 'A folder…', () => void addFolder()),
        entry('library', 'A library…', () => libraryMenu(anchor)),
        entry('link', 'A link…', () => {
          adding = true;
          drawn = '';
          render();
        })
      ),
      'below',
      { focus: true }
    );
  };

  const linkField = (): HTMLElement => {
    const input = h('input', { class: 'input', type: 'url', placeholder: 'https://…', 'aria-label': 'Address of the link' });
    const done = () => {
      adding = false;
      drawn = '';
      render();
    };
    const commit = async () => {
      const link = parseLink(input.value);
      if (!link) {
        toast('Write a web address that starts with http:// or https://.', 'error');
        input.focus();
        return;
      }
      await add('link', link);
      done();
    };
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        void commit();
      } else if (e.key === 'Escape') {
        e.preventDefault();
        done();
      }
    });
    setTimeout(() => input.focus());
    return h('div', { class: 'memory-add project-source-add' }, input, button({ variant: 'primary', label: 'Add', onClick: () => void commit() }), button({ variant: 'secondary', label: 'Cancel', onClick: done }));
  };

  const row = (source: ProjectSource): HTMLElement => {
    const label = sourceLabel(source, libraries);
    const target = source.kind === 'library' ? null : source.target;
    const name =
      source.kind === 'link'
        ? h('a', { class: 'project-source-name no-translate', href: source.target, target: '_blank', rel: 'noopener noreferrer' }, label)
        : source.kind === 'library'
          ? h('button', { type: 'button', class: 'project-source-name project-source-button no-translate', on: { click: () => openLibrary('files') } }, label)
          : h('span', { class: 'project-source-name no-translate' }, label);
    return h(
      'li',
      { class: 'project-source-row' },
      icon(SOURCE_ICONS[source.kind], 16),
      h('span', { class: 'project-source-main' }, name, target && label !== target ? h('small', { class: 'muted project-source-target no-translate' }, target) : null),
      iconButton({ icon: 'trash', title: 'Remove', size: 'sm', onClick: () => remove(source) })
    );
  };

  function render() {
    const sources = ctx.project()?.sources ?? [];
    const key = JSON.stringify([sources, libraries, adding]);
    if (key === drawn) return;
    drawn = key;
    const addButton = button({ variant: 'secondary', icon: 'plus', label: 'Add a source', onClick: () => addMenu(addButton) });
    clear(
      el,
      h(
        'div',
        { class: 'project-panel-head' },
        h('p', { class: 'muted project-intro grow' }, 'The folders, libraries and links this project draws on, kept with the project. Chats do not read them; they read the reference files above.'),
        addButton
      ),
      adding ? linkField() : null,
      sources.length ? h('ul', { class: 'project-source-list', 'aria-label': 'Sources' }, sources.map(row)) : h('p', { class: 'muted empty-line' }, 'No sources yet.')
    );
  }

  render();
  void invoke<Library[]>('chat_list_libraries')
    .then((libs) => {
      libraries = libs.map((l) => ({ id: l.id, name: l.name }));
      render();
    })
    .catch(() => {});
  return { el, update: render };
}
