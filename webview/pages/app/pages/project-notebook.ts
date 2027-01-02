/**
 * The project page's Notebook tab (roadmap R4.3, design D8 of `project-notebook`): the project's
 * notebook rendered, who updated it and when, Edit in the document editor (R2.14), the history
 * with Restore, and "Update now". Cortex writes the notebook in the background from the cards of
 * the chats that share with the project; the sections the person wrote or changed are theirs,
 * and the tab marks them. The notebook's text is model output, so it reaches the page only
 * through `ui/markdown.ts`.
 */
import { api, type NotebookVersion, type NotebookView } from '../core/api';
import { reported } from '../core/call';
import { plural } from '../core/plural';
import { citedSection } from '../core/project-citations';
import { state } from '../core/state';
import { Marks } from '../canvas/classification';
import { documentEditor, type DocumentEditor } from '../canvas/document-editor';
import { DocumentDraft } from '../canvas/editor/draft';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { markdown } from '../ui/markdown';
import { scrollBehavior } from '../ui/motion';
import { toast } from '../ui/overlay';
import { button, emptyState } from '../ui/ui';
import type { PanelContext, ProjectPanel } from './project-panels';
import { dateTime } from '../core/locale';

/** What the tab shows. */
type Mode = { kind: 'read' } | { kind: 'edit' } | { kind: 'history' } | { kind: 'version'; number: number; text: string };

/** A version's time, as the user reads dates and times. */
function when(at: string): string {
  return dateTime(at);
}

function byline(view: NotebookView): string {
  const last = view.versions[view.versions.length - 1];
  const at = when(last?.at ?? view.updatedAt);
  return last?.byCortex ? `Updated by Cortex on ${at}` : `Updated by you on ${at}`;
}

/** What a version did, from the message the backend wrote in English, as a translatable sentence. */
function versionMessage(v: NotebookVersion): string | null {
  const message = v.message ?? '';
  const updated = message.match(/^Updated from (\d+) chats?$/);
  if (updated) return plural(Number(updated[1]), { one: 'Updated from {0} chat', other: 'Updated from {0} chats' });
  const restored = message.match(/^Restored version (\d+)$/);
  if (restored) return `Restored version ${restored[1]}`;
  if (message === 'Edited') return 'Edited';
  if (v.number === 1) return 'Started';
  return null;
}

function versionLabel(v: NotebookVersion): string {
  return v.byCortex ? `Version ${v.number}, by Cortex` : `Version ${v.number}, by you`;
}

export function notebookPanel(ctx: PanelContext): ProjectPanel {
  const el = h('div', { class: 'project-notebook' });
  const page = state.view;
  let citation = page.kind === 'project' && page.id === ctx.projectId && page.citation?.tab === 'notebook' ? page.citation : null;
  /** `undefined` while it loads; `null` when the project has none. */
  let view: NotebookView | null | undefined;
  let mode: Mode = { kind: 'read' };
  let editor: DocumentEditor | null = null;
  let draft: DocumentDraft | null = null;
  /** The source text area, when the person chose to edit the Markdown itself. */
  let source: HTMLTextAreaElement | null = null;
  let updating = false;
  let seen = state.notebooks.get(ctx.projectId) ?? 0;
  // Only while it is read: an editor that is drawn again starts again.
  const marks = new Marks(ctx.projectId, 'project-notebook', () => mode.kind === 'read' && render());

  const closeEditor = () => {
    editor?.close();
    editor = null;
    draft = null;
    source = null;
  };

  const load = async () => {
    try {
      view = await reported(api.projectNotebook(ctx.projectId));
      await marks.read();
    } catch {
      view = null;
    }
    render();
    if (citation && el.isConnected) {
      const section = citedSection(view?.markdown ?? '', citation);
      const expected = markdown(`## ${citation.key}`).querySelector('h2')?.textContent;
      citation = null;
      const headings = el.querySelectorAll<HTMLElement>('.notebook-body > h2');
      const target = section && section.count === headings.length ? headings[section.index] : null;
      // Markdown can add headings (e.g. Setext) or absorb them into other blocks.
      const heading = target?.cloneNode(true) as HTMLElement | undefined;
      heading?.querySelectorAll('.app-text').forEach((mark) => mark.remove());
      if (!target || !expected || heading?.textContent !== expected) return toast('This project source is no longer available.');
      target.scrollIntoView({ behavior: scrollBehavior(), block: 'center' });
      target.classList.add('flash');
    }
  };

  const updateNow = async () => {
    if (updating) return;
    updating = true;
    render();
    const before = view?.versions.length ?? 0;
    try {
      const next = await reported(api.refreshProjectNotebook(ctx.projectId));
      view = next;
      await marks.read();
      if ((next?.versions.length ?? 0) === before) toast('The notebook is up to date.');
    } catch {
      /* Already shown. */
    } finally {
      updating = false;
      render();
    }
  };

  const startEdit = () => {
    closeEditor();
    const text = view?.markdown ?? '';
    draft = new DocumentDraft(text, view?.versions.length ?? 0);
    const d = draft;
    editor = documentEditor({
      draft: d,
      onSave: () => void save(),
      onSource: () => void showSource(),
    });
    mode = { kind: 'edit' };
    render();
    setTimeout(() => editor?.focus());
  };

  const showSource = async () => {
    if (!editor || !draft) return;
    draft.markdown = await editor.flush();
    editor.close();
    editor = null;
    source = h('textarea', { class: 'input textarea notebook-source', rows: 18, 'aria-label': 'Notebook source' });
    source.value = draft.markdown;
    source.addEventListener('input', () => {
      if (draft && source) draft.markdown = source.value;
    });
    render();
    source.focus();
  };

  const save = async () => {
    if (!draft) return;
    if (editor) draft.markdown = await editor.flush();
    try {
      const result = await draft.save(async (markdown) => {
        const saved = await reported(api.saveProjectNotebook(ctx.projectId, markdown, view?.markdown ?? null));
        view = saved;
        return { versions: saved?.versions ?? [] };
      });
      if (result === null) return;
    } catch {
      return; // Already shown; the draft stays.
    }
    await marks.read();
    closeEditor();
    mode = { kind: 'read' };
    render();
  };

  const cancel = () => {
    closeEditor();
    mode = { kind: 'read' };
    render();
  };

  const openVersion = async (number: number) => {
    try {
      const text = await reported(api.projectNotebookVersion(ctx.projectId, number));
      mode = { kind: 'version', number, text };
      render();
    } catch {
      /* Already shown. */
    }
  };

  const restore = async (number: number) => {
    try {
      view = await reported(api.restoreProjectNotebook(ctx.projectId, number, view?.markdown ?? null));
      await marks.read();
      toast(`Version ${number} restored.`);
      mode = { kind: 'read' };
      render();
    } catch {
      /* Already shown. */
    }
  };

  /** A heading as it is read, without its Markdown. */
  const plain = (heading: string) => (markdown(`## ${heading}`).textContent ?? '').trim().toLowerCase();

  /** The notebook rendered, with "Yours" beside the headings of the person's sections, and a badge beside what is confidential because of its chat. */
  const body = (text: string, yours: readonly string[], byChat: readonly string[] = []) => {
    const out = h('div', { class: 'notebook-body markdown' }, markdown(text));
    const mine = new Set(yours.map((y) => y.trim().toLowerCase()));
    const kept = new Map(byChat.map((heading) => [heading && plain(heading), heading]));
    for (const h2 of out.querySelectorAll('h2')) {
      const name = (h2.textContent ?? '').trim().toLowerCase();
      const badge = marks.badge(kept.get(name) ?? '');
      if (badge && name) h2.append(badge);
      if (mine.has(name)) {
        h2.append(h('span', { class: 'notebook-yours app-text', title: 'You wrote or changed this section: Cortex does not change it' }, 'Yours'));
      }
    }
    // What is before the first heading.
    if (kept.has('')) out.prepend(marks.badge('')!);
    return out;
  };

  const updateButton = () => button({ variant: 'secondary', size: 'sm', icon: 'retry', label: updating ? 'Updating…' : 'Update now', disabled: updating, onClick: () => void updateNow() });

  const render = () => {
    if (view === undefined) {
      clear(el, h('p', { class: 'muted' }, 'Loading the notebook…'));
      return;
    }
    if (mode.kind === 'edit') {
      clear(
        el,
        h(
          'div',
          { class: 'notebook-bar' },
          h('strong', {}, 'Editing the notebook'),
          h('div', { class: 'notebook-actions' }, button({ variant: 'secondary', size: 'sm', label: 'Cancel', onClick: cancel }), button({ variant: 'primary', size: 'sm', label: 'Save', onClick: () => void save() }))
        ),
        source ?? editor?.element ?? null
      );
      return;
    }
    if (mode.kind === 'history' && view) {
      const versions = [...view.versions].reverse();
      clear(
        el,
        h('div', { class: 'notebook-bar' }, h('strong', {}, 'History'), button({ variant: 'secondary', size: 'sm', icon: 'back', label: 'Back', onClick: () => ((mode = { kind: 'read' }), render()) })),
        h(
          'ul',
          { class: 'notebook-history', 'aria-label': 'Versions of the notebook' },
          versions.map((v) =>
            h(
              'li',
              {},
              h(
                'button',
                { type: 'button', class: 'notebook-version', on: { click: () => void openVersion(v.number) } },
                icon(v.byCortex ? 'sparkle' : 'user', 15),
                h('span', { class: 'notebook-version-label' }, versionLabel(v)),
                versionMessage(v) ? h('span', { class: 'muted' }, versionMessage(v)) : null,
                h('span', { class: 'muted notebook-version-at' }, when(v.at))
              )
            )
          )
        )
      );
      return;
    }
    if (mode.kind === 'version' && view) {
      const number = mode.number;
      const current = number === view.versions.length;
      clear(
        el,
        h(
          'div',
          { class: 'notebook-bar' },
          h('strong', {}, `Version ${number}`),
          h(
            'div',
            { class: 'notebook-actions' },
            button({ variant: 'secondary', size: 'sm', icon: 'back', label: 'Back', onClick: () => ((mode = { kind: 'history' }), render()) }),
            current ? null : button({ variant: 'primary', size: 'sm', icon: 'undo', label: 'Restore this version', onClick: () => void restore(number) })
          )
        ),
        body(mode.text, [])
      );
      return;
    }
    if (!view?.markdown.trim()) {
      clear(
        el,
        emptyState(
          'book',
          'No notebook yet',
          "Cortex writes the notebook from what this project's chats decide and find, a little after they answer. You can also start it yourself.",
          button({ variant: 'primary', icon: 'edit', label: 'Write it', onClick: startEdit }),
          updateButton()
        )
      );
      return;
    }
    const current = view;
    clear(
      el,
      h(
        'div',
        { class: 'notebook-bar' },
        h('span', { class: 'muted notebook-byline' }, byline(current)),
        h(
          'div',
          { class: 'notebook-actions' },
          marks.control(),
          updateButton(),
          button({ variant: 'secondary', size: 'sm', icon: 'clock', label: 'History', onClick: () => ((mode = { kind: 'history' }), render()) }),
          button({ variant: 'secondary', size: 'sm', icon: 'edit', label: 'Edit', onClick: startEdit })
        )
      ),
      marks.unread(),
      h('p', { class: 'muted notebook-note' }, 'Cortex keeps this notebook from the chats that share with the project. Sections you write or change are yours: Cortex does not change them.'),
      body(current.markdown, current.yours, marks.byChat)
    );
  };

  render();
  void load();
  return {
    el,
    dirty: () => draft !== null,
    update() {
      // Cortex saved a new version in the background: read it, unless the person is editing.
      const stamp = state.notebooks.get(ctx.projectId) ?? 0;
      if (stamp !== seen) {
        seen = stamp;
        if (mode.kind === 'read' || mode.kind === 'history') void load();
      }
    },
    dispose() {
      closeEditor();
    },
  };
}
