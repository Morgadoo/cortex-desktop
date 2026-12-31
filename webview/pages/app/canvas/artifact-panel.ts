/**
 * The artifact panel: any artifact (document, presentation, sheet, app, diagram, code, image) in the side
 * panel with one header for all of them (title, type, "Version N of M", View/Source, Export),
 * its history, and the review of a change the model just made, with Accept and Undo.
 *
 * Undo and Restore copy an earlier version as a new one (`chat_restore_canvas`), so history is
 * never lost. The header's contents come from `artifact-model.ts`.
 *
 * A document can be edited here (R2.14): "Edit" swaps the view for the formatting editor
 * (`document-editor.ts`) and Source for its Markdown in a text area; both work on one draft, and
 * Save makes one version through `chat_save_canvas`.
 */
import { savedDataItem } from './app-storage';
import { callQuiet, invoke, reported, shown } from '../core/call';
import { state } from '../core/state';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { markdown } from '../ui/markdown';
import { actionToast, confirmDialog, modal, popover, toast } from '../ui/overlay';
import { button, iconButton, modalHeader } from '../ui/ui';
import { markdownToolbar } from '../ui/mdformat';
import { improveButton } from '../chat/improve';
import { type DocumentEditor, documentEditor } from './document-editor';
import { DocumentDraft } from './editor/draft';
import { appUrl } from './app-files';
import { appCodeText, appFrame, codeView, mouseHint, openAppWindow } from './app-view';
import { type Artifact, type ArtifactKind, type ExportEntry, headerModel, initialVersionIndex, reviewActions, reviewOf, reviewOpensOnChanges, type View } from './artifact-model';
import { openRecordedVersion, type RecordedOutcome } from './recorded-artifact';
import { diffView } from './changes';
// Adds Word and PDF to the document Export menu.
import './document-export';
import { diagramFrame, exportDiagram, isMarp } from './diagrams';
// A presentation's slide view; adds PDF and Markdown to its Export menu.
import { presentationView } from './presentation';
import { appPage, shareLink } from './share';
import { splitSheets } from './sheet';
import { showValues } from './sheet-values';
import { closePanel, hasPanel, openPanelId, openSidePanel } from './side-panel';
import { classificationBadge, classificationItems, classifies, setClassification } from './classification';
import { formatWhen } from '../core/locale';

const api = {
  get: (id: string) => invoke<Artifact>('chat_get_canvas', { id }),
  restore: (id: string, version: number) => invoke<Artifact>('chat_restore_canvas', { id, version }),
  save: (id: string, title: string, content: string) => invoke<Artifact>('chat_save_canvas', { id, title, content }),
  export: (id: string) => invoke<boolean>('chat_export_canvas', { id }),
};

/** A document as shown: Marp decks as slides, everything else as Markdown. */
export function documentView(content: string): Node {
  return isMarp(content) ? diagramFrame(content, 'marp') : markdown(content, { breaks: true });
}

/** Where an image artifact's version is served (the current one when `version` is 0). */
export function imageUrl(id: string, version = 0): string {
  return `${appUrl(id).replace(/\?.*$/, '')}${version ? String(version) : ''}`;
}

/** A code file as a fenced block, with a fence longer than any run of backquotes inside. */
function codeBlock(content: string, language = ''): Node {
  const longest = Math.max(2, ...(content.match(/`+/g) ?? []).map((run) => run.length));
  const fence = '`'.repeat(longest + 1);
  return markdown(`${fence}${language}\n${content}\n${fence}`);
}

/** How a text artifact reads in a card: a diagram drawn, code highlighted, a document rendered. */
export function textView(kind: string, content: string, language = ''): Node {
  if (kind === 'diagram') return diagramFrame(content, 'mermaid');
  if (kind === 'slides') return diagramFrame(content, 'marp');
  if (kind === 'code') return codeBlock(content, language);
  return documentView(content);
}

/** A sheet as read-only tables, one per sheet with its name. */
function sheetView(content: string): HTMLElement {
  const sheets = splitSheets(content);
  const cells = sheets.map((s) => s.rows.map((row, r) => row.map((cell) => h(r === 0 ? 'th' : 'td', {}, cell))));
  return h(
    'div',
    { class: 'artifact-sheet' },
    sheets.map((s, i) =>
      h(
        'div',
        {},
        sheets.length > 1 ? h('h4', { class: 'no-translate' }, s.name) : null,
        h(
          'table',
          { class: 'sheet no-translate' },
          cells[i]!.map((row, r) => h('tr', { class: r === 0 ? 'header-row' : '' }, row))
        )
      )
    ),
    showValues(sheets, cells)
  );
}

function sourceLanguage(artifact: Artifact): string {
  if (artifact.kind === 'app') return 'html';
  if (artifact.kind === 'document' || artifact.kind === 'slides') return 'md';
  return artifact.language || artifact.title;
}

/** The text of a version that the source view and the change view compare. */
function sourceText(kind: ArtifactKind, content: string): string {
  return kind === 'app' ? appCodeText(content) : content;
}

interface Shown {
  artifact: Artifact;
  /** Index of the version on screen. */
  at: number;
  view: View;
  mode: 'plain' | 'history' | 'review';
  /** History and review: whether what changed from the version before is shown, or the version itself. */
  changes: boolean;
  /** Review: the version the model's change saved. */
  saved: number;
  /** The diagram frame on screen, for SVG and PNG export. */
  frame: HTMLIFrameElement | null;
  /** A document being edited: its draft, and the editor once drawn (kept across redraws). */
  edit: { draft: DocumentDraft; editor: DocumentEditor | null } | null;
  /** What the editor's own keys and notice call: Save, and switching to Source. */
  actions: { save: () => void; source: () => void } | null;
}

/** Documents being edited in the panel, by id, with the panel showing them, so unsaved edits are not replaced. */
const editing = new Map<string, { s: Shown; root: HTMLElement }>();

/** The body of version `at` in `view`. */
function body(s: Shown): HTMLElement {
  const { artifact } = s;
  const kind = headerModel(artifact).kind;
  const version = artifact.versions[s.at];
  const content = version?.content ?? '';
  s.frame = null;
  if (s.edit) return editBody(s);
  let inner: Node;
  if (kind === 'image') inner = h('img', { class: 'artifact-image', src: imageUrl(artifact.id, s.at + 1), alt: artifact.title });
  else if (s.view === 'source') inner = kind === 'app' ? codeView(content) : h('pre', { class: 'step-pre canvas-source', 'data-syntax': sourceLanguage(artifact) }, content);
  else if (kind === 'app') inner = appFrame(artifact.id, s.at + 1);
  else if (kind === 'slides') inner = presentationView(artifact.id, content);
  else if (kind === 'sheet') inner = sheetView(content);
  else if (kind === 'diagram') inner = s.frame = diagramFrame(content, 'mermaid');
  else if (kind === 'code') inner = codeBlock(content, artifact.language || artifact.title.match(/\.([\w+-]+)$/)?.[1]);
  else inner = documentView(content);
  const scroll = s.view === 'source' || (kind !== 'app' && kind !== 'slides');
  const hint = kind === 'app' && s.view !== 'source' ? mouseHint(content) : null;
  return h('div', { class: `panel-body artifact-body kind-${kind}` }, hint, scroll ? h('div', { class: 'artifact-scroll markdown' }, inner) : inner);
}

/** The body while editing: the formatting editor, or the draft's Markdown in a text area. */
function editBody(s: Shown): HTMLElement {
  const edit = s.edit!;
  if (s.view === 'view') {
    edit.editor ??= documentEditor({
      draft: edit.draft,
      onSave: () => s.actions?.save(),
      onSource: () => s.actions?.source(),
    });
    return h('div', { class: 'panel-body artifact-body kind-document editing' }, edit.editor.element);
  }
  const area = h('textarea', { class: 'input textarea mono canvas-editor doc-source-editor', 'aria-label': 'Markdown source' });
  area.value = edit.draft.markdown;
  const changed = () => {
    edit.draft.markdown = area.value;
  };
  area.addEventListener('input', changed);
  area.addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === 's') {
      e.preventDefault();
      s.actions?.save();
    }
  });
  queueMicrotask(() => area.focus());
  return h('div', { class: 'panel-body artifact-body kind-document editing' }, h('div', { class: 'doc-source' }, h('div', { class: 'doc-source-tools' }, markdownToolbar(area, changed), improveButton(area, changed, s.artifact.id)), area));
}

/** Runs an Export entry: its own `run`, or one of the ways the panel knows. */
async function runExport(entry: ExportEntry, s: Shown) {
  const kind = headerModel(s.artifact).kind;
  const content = s.artifact.versions[s.at]?.content ?? '';
  if (entry.run) return entry.run({ artifact: s.artifact, content, frame: () => s.frame });
  if (entry.action === 'copy') {
    await navigator.clipboard.writeText(sourceText(kind, content));
    return toast('Copied.');
  }
  if (entry.action === 'svg' || entry.action === 'png') {
    if (!s.frame) return toast('Switch to View to export the drawing.');
    return exportDiagram(s.frame, entry.action);
  }
  const saved = await reported(api.export(s.artifact.id)).catch(shown);
  if (saved) toast('Saved.');
}

/** The menu of `entries` under `anchor`; choosing one runs it on what `s` shows. */
function showExports(anchor: HTMLElement, entries: ExportEntry[], s: Shown) {
  const close = popover(
    anchor,
    h(
      'div',
      { class: 'menu' },
      entries.map((entry) =>
        h(
          'button',
          {
            class: 'menu-item',
            on: {
              click: () => {
                close();
                void runExport(entry, s);
              },
            },
          },
          h('span', {}, entry.label)
        )
      )
    ),
    'below',
    { focus: true } // The menu sits at the end of the page, out of Tab's reach.
  );
}

/** The Export menu, built from the type's list. */
function exportMenu(entries: ExportEntry[], s: Shown): HTMLElement {
  const trigger = button({ variant: 'subtle', size: 'sm', icon: 'download', title: 'Export', class: 'artifact-export' });
  // An element of its own, so a narrow panel can leave only the icon.
  trigger.append(h('span', {}, 'Export'));
  trigger.addEventListener('click', () => showExports(trigger, entries, s));
  return trigger;
}

/**
 * The Export menu of artifact `id` under `anchor`, from outside the panel (a gallery card): the
 * same entries and the same exports as the panel's, on the current version, less those that need
 * the drawing on screen (a diagram's SVG and PNG), which stay in the panel.
 */
export async function exportArtifactMenu(anchor: HTMLElement, id: string) {
  const artifact = await reported(api.get(id)).catch(shown);
  if (!artifact?.versions.length) return;
  const s: Shown = { artifact, at: artifact.versions.length - 1, view: 'view', mode: 'plain', changes: false, saved: 0, frame: null, edit: null, actions: null };
  showExports(
    anchor,
    headerModel(artifact).exports.filter((e) => e.action !== 'svg' && e.action !== 'png'),
    s
  );
}

/** "by you, 16 Dec, 10:42": who made a version and when. */
function byline(author: string, at: string): HTMLElement {
  const when = formatWhen(at, { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' });
  return h('small', { class: 'muted' }, h('span', {}, author === 'user' ? 'by you' : 'by the assistant'), h('span', { class: 'no-translate' }, `, ${when}`));
}

/** Goes between a version and what changed in it from the one before. */
function changesButton(s: Shown, redraw: () => void): HTMLButtonElement {
  const toggle = button({
    variant: s.changes ? 'secondary' : 'subtle',
    size: 'sm',
    label: 'Show changes',
    onClick: () => {
      s.changes = !s.changes;
      redraw();
    },
  });
  toggle.setAttribute('aria-pressed', String(s.changes));
  toggle.disabled = s.at === 0 || headerModel(s.artifact).kind === 'image';
  return toggle;
}

/** The strip under the header: stepping through versions, or the review's Accept and Undo. */
function strip(s: Shown, redraw: () => void, restore: (version: number, done: string) => Promise<void>): HTMLElement | null {
  const { artifact } = s;
  const count = artifact.versions.length;
  if (s.mode === 'review') {
    const actions = reviewActions(api, artifact, s.saved);
    const accept = button({
      variant: 'primary',
      size: 'sm',
      icon: 'check',
      label: 'Accept',
      onClick: () => {
        s.artifact = actions.accept();
        s.mode = 'plain';
        s.changes = false;
        s.at = s.artifact.versions.length - 1;
        redraw();
      },
    });
    const undo = button({
      variant: 'secondary',
      size: 'sm',
      icon: 'reset',
      label: 'Undo',
      onClick: () => void restore(s.saved - 1, 'Undone. The earlier version is back as a new version.'),
    });
    return h(
      'div',
      { class: 'canvas-history artifact-review' },
      h('span', { class: 'history-label' }, 'Keep this change?'),
      h('span', { class: 'spacer' }),
      headerModel(artifact).kind === 'image' ? null : changesButton(s, redraw),
      undo,
      accept
    );
  }
  if (s.mode !== 'history') return null;
  const version = artifact.versions[s.at]!;
  const step = (by: number) => () => {
    s.at += by;
    redraw();
  };
  const older = iconButton({ icon: 'back', title: 'Older version', size: 'sm', onClick: step(-1) });
  const newer = iconButton({ icon: 'forward', title: 'Newer version', size: 'sm', onClick: step(1) });
  older.disabled = s.at === 0;
  newer.disabled = s.at === count - 1;
  const back =
    s.at < count - 1 ? button({ variant: 'secondary', size: 'sm', icon: 'reset', label: 'Restore this version', onClick: () => void restore(s.at + 1, 'Restored as a new version. The assistant sees it on its next reply.') }) : null;
  return h('div', { class: 'canvas-history' }, older, newer, byline(version.author, version.at), h('span', { class: 'spacer' }), changesButton(s, redraw), back);
}

/** What the header's editing buttons do; `showArtifact` provides them. */
interface EditControls {
  start: () => void;
  save: () => void;
  cancel: () => void;
  view: (view: View) => void;
}

/** The header's "More" menu: an app's saved data, and the classification (R5.10) where the person deals with it. Nothing to show, no button. */
function moreMenu(s: Shown, redraw: () => void): HTMLElement | null {
  const app = headerModel(s.artifact).kind === 'app';
  if (!app && !classifies(s.artifact.classification)) return null;
  const trigger = iconButton({
    icon: 'more',
    title: 'More actions',
    size: 'sm',
    onClick: () => {
      const close = popover(
        trigger,
        h(
          'div',
          { class: 'menu' },
          app ? savedDataItem(s.artifact.id, s.artifact.title, () => close(), !classifies(s.artifact.classification)) : null,
          classifies(s.artifact.classification)
            ? classificationItems(
                s.artifact.classification,
                () => close(),
                (c) =>
                  void setClassification(s.artifact.id, c).then(async (done) => {
                    if (!done) return;
                    // Only the classification changed (no new version): the rest on screen stays as it is.
                    const fresh = await api.get(s.artifact.id).catch(() => null);
                    s.artifact = { ...s.artifact, classification: fresh?.classification ?? c };
                    redraw();
                  })
              )
            : null
        ),
        'below',
        { focus: true }
      );
    },
  });
  return trigger;
}

/** The panel's header: the same for every type. While editing, Cancel and Save take Export's place. */
function header(s: Shown, redraw: () => void, ctl: EditControls): HTMLElement {
  const model = headerModel(s.artifact, s.at);
  const close = iconButton({ icon: 'close', title: 'Close', size: 'sm', onClick: closePanel });
  const versionLabel = h('span', {}, `Version ${model.version.number} of ${model.version.count}`);
  // While editing, the history stays shut: the draft is of the current version.
  const version = s.edit
    ? h('span', { class: 'artifact-version editing' }, icon('clock', 13), versionLabel)
    : h(
        'button',
        {
          class: `artifact-version${s.mode === 'history' ? ' active' : ''}`,
          title: 'Versions and changes',
          on: {
            click: () => {
              s.mode = s.mode === 'history' ? 'plain' : 'history';
              s.changes = false;
              if (s.mode === 'plain') s.at = s.artifact.versions.length - 1;
              redraw();
            },
          },
        },
        icon('clock', 13),
        versionLabel
      );
  const views =
    model.views.length > 1 && s.mode !== 'review'
      ? h(
          'div',
          { class: 'segmented artifact-views' },
          model.views.map((v) =>
            h(
              'button',
              {
                class: `seg${s.view === v ? ' active' : ''}`,
                on: {
                  click: () => {
                    if (s.edit) return ctl.view(v);
                    s.view = v;
                    redraw();
                  },
                },
              },
              v === 'view' ? 'View' : 'Source'
            )
          )
        )
      : null;
  const content = s.artifact.versions[s.at]?.content ?? '';
  const appTools =
    model.kind === 'app'
      ? h(
          'div',
          { class: 'panel-tools' },
          iconButton({
            icon: 'expand',
            title: 'Full screen',
            size: 'sm',
            onClick: () => void modal((done) => h('div', { class: 'app-modal' }, modalHeader(model.title, done), mouseHint(s.artifact.versions[s.at]?.content ?? ''), appFrame(s.artifact.id, s.at + 1)), true),
          }),
          iconButton({ icon: 'share', title: 'Open in a window of its own', size: 'sm', onClick: () => openAppWindow(s.artifact.id) }),
          iconButton({ icon: 'link', title: 'Share a link on your network', size: 'sm', onClick: () => void shareLink(model.title, appPage(content, model.title), true) })
        )
      : null;
  return h(
    'div',
    { class: 'panel-head artifact-head' },
    close,
    h('div', { class: 'artifact-heading' }, h('strong', { class: 'panel-title canvas-title' }, model.title), h('span', { class: 'artifact-type muted' }, model.typeLabel)),
    // Its own item in the header (a shield, named by its tooltip), so it never covers the rest.
    classificationBadge(s.artifact.classification, true),
    version,
    views,
    appTools,
    ...(s.edit
      ? [button({ variant: 'subtle', size: 'sm', label: 'Cancel', onClick: ctl.cancel }), button({ variant: 'primary', size: 'sm', icon: 'check', label: 'Save', title: 'Save (Ctrl+S)', onClick: ctl.save })]
      : [
          // A document's current version can be edited with formatting (not in a review or an older version).
          model.kind === 'document' && s.mode !== 'review' && s.at === s.artifact.versions.length - 1 ? iconButton({ icon: 'edit', title: 'Edit', size: 'sm', onClick: ctl.start }) : null,
          exportMenu(model.exports, s),
          moreMenu(s, redraw),
        ])
  );
}

type OpenOptions = { review?: number; history?: boolean; edit?: boolean; versionIndex?: number };

/**
 * Opens artifact `id` in the side panel. `review` is the version a model change just saved: the
 * panel opens on it, with what changed, Accept and Undo. `history` opens the version strip; `edit`
 * opens a document in the formatting editor.
 */
export async function openArtifact(id: string, opts: OpenOptions = {}): Promise<boolean> {
  if (!hasPanel()) return false;
  // Unsaved edits are never thrown away: opening the document again shows them, and a model
  // change waits until they are saved or cancelled.
  const open = editing.get(id);
  if (open?.s.edit?.draft.changed) {
    if (opts.review !== undefined) {
      toast('The assistant changed this document. Save or cancel your edits to see its change.');
      return false;
    }
    openSidePanel(id, open.root, open.s.artifact.title);
    return true;
  }
  if (open) stopEditing(open.s);
  const artifact = await api.get(id).catch(() => null);
  if (!artifact?.versions.length) return false;
  return showArtifact(id, artifact, opts);
}

/** The caller switches `current` to the run's chat in `onReady`, once the result is verified. */
export async function openRecordedArtifact(id: string, versionId: string, current: () => boolean, onReady: () => void): Promise<RecordedOutcome> {
  return openRecordedVersion(id, versionId, {
    current,
    visit: () => state.visit,
    onReady,
    get: api.get,
    // Other documents keep their own tab and draft; an unchanged editor can be closed safely.
    hasDraft: () => Boolean(editing.get(id)?.s.edit?.draft.changed),
    frame: (done) => requestAnimationFrame(done),
    show: (artifact, versionIndex) => {
      if (!hasPanel()) return false;
      // Only a detached, unchanged editor for this tab can remain after the final check.
      const open = editing.get(id);
      if (open) stopEditing(open.s);
      return showArtifact(id, artifact, { versionIndex });
    },
  });
}

/** Render the snapshot in which the requested version was resolved, without a second read. */
function showArtifact(id: string, artifact: Artifact, opts: OpenOptions): boolean {
  const index = initialVersionIndex(artifact, opts.versionIndex);
  if (index === null) return false;
  // For the gallery's "Opened 2 h ago" (gallery-previews D8); a failure only loses that line.
  void callQuiet('chat_artifact_opened', { id });
  const reviewing = opts.review !== undefined && reviewOf(artifact, opts.review) !== null;
  const s: Shown = {
    artifact,
    at: reviewing ? opts.review! - 1 : index,
    view: 'view',
    mode: reviewing ? 'review' : opts.history ? 'history' : 'plain',
    changes: reviewing && reviewOpensOnChanges(headerModel(artifact).kind),
    saved: opts.review ?? 0,
    frame: null,
    edit: null,
    actions: null,
  };
  const root = h('div', { class: 'panel-inner artifact-panel' });
  const ctl: EditControls = {
    start: () => {
      const current = s.artifact.versions[s.artifact.versions.length - 1]!;
      s.at = s.artifact.versions.length - 1;
      s.mode = 'plain';
      s.view = 'view';
      s.edit = { draft: new DocumentDraft(current.content, s.artifact.versions.length), editor: null };
      editing.set(s.artifact.id, { s, root });
      redraw();
    },
    save: () => void saveEdit(),
    cancel: () => void cancelEdit(),
    view: (view) => void switchView(view),
  };
  s.actions = { save: ctl.save, source: () => ctl.view('source') };
  /** The draft as it stands, with what is still being typed in the editor. */
  const flushed = async () => {
    if (s.edit?.editor && s.view === 'view') await s.edit.editor.flush();
    return s.edit;
  };
  const switchView = async (view: View) => {
    if (!s.edit || view === s.view) return;
    await flushed();
    s.view = view;
    redraw();
  };
  const leave = (artifact?: Artifact) => {
    stopEditing(s);
    if (artifact) s.artifact = artifact;
    s.at = s.artifact.versions.length - 1;
    s.view = 'view';
    redraw();
  };
  const saveEdit = async () => {
    const edit = await flushed();
    if (!edit) return;
    try {
      const result = await reported(edit.draft.save((markdown) => api.save(s.artifact.id, s.artifact.title, markdown)));
      if (!result) return;
      if (result.kind === 'unchanged') return leave();
      leave(await api.get(s.artifact.id).catch(() => s.artifact));
      toast(result.newer ? 'Saved. The assistant changed this document while you were editing; its version is in the history.' : 'Saved. The assistant sees your edit on its next reply.');
    } catch {
      // Already shown; the draft stays open.
    }
  };
  const cancelEdit = async () => {
    const edit = await flushed();
    if (!edit) return;
    if (edit.draft.changed && !(await confirmDialog('Discard your changes?', 'Your edits to this document have not been saved.', 'Discard'))) return;
    leave();
  };
  const redraw = () => {
    const kind = headerModel(s.artifact).kind;
    let main: HTMLElement;
    const review = s.mode === 'review' ? reviewOf(s.artifact, s.saved) : null;
    const previous = s.artifact.versions[s.at - 1];
    if (review && s.changes)
      main = h('div', { class: 'panel-body artifact-body' }, h('div', { class: 'artifact-scroll' }, diffView(sourceText(kind, review.before.content), sourceText(kind, review.after.content), sourceLanguage(s.artifact))));
    else if (s.mode === 'history' && s.changes && previous)
      main = h('div', { class: 'panel-body artifact-body' }, h('div', { class: 'artifact-scroll' }, diffView(sourceText(kind, previous.content), sourceText(kind, s.artifact.versions[s.at]!.content), sourceLanguage(s.artifact))));
    else main = body(s);
    root.replaceChildren(header(s, redraw, ctl), strip(s, redraw, restore) ?? '', main);
  };
  const restore = async (version: number, done: string) => {
    try {
      s.artifact = await reported(api.restore(s.artifact.id, version));
      s.at = s.artifact.versions.length - 1;
      s.mode = 'plain';
      s.changes = false;
      redraw();
      toast(done);
    } catch {
      // Already shown.
    }
  };
  if (opts.edit && headerModel(artifact).kind === 'document' && !reviewing) ctl.start();
  else redraw();
  openSidePanel(id, root, artifact.title);
  return true;
}

/** Ends editing `s`: the editor stops listening and the document is no longer marked as edited. */
function stopEditing(s: Shown) {
  s.edit?.editor?.close();
  s.edit = null;
  if (editing.get(s.artifact.id)?.s === s) editing.delete(s.artifact.id);
}

/**
 * Changes already put up for review, so a re-drawn turn does not reopen them: the artifact and the
 * version saved. The call's own id is no key, because some servers use the same ones in every chat.
 */
const reviewed = new Set<string>();

/**
 * Opens the review of a change the model just made, once per version. With `made`, the model is still
 * improving what it made in this turn: whoever has it open keeps it as it is, and may take the newer one.
 */
export function reviewChange(id: string, saved: number, made = false) {
  const change = `${id}@${saved}`;
  if (reviewed.has(change) || saved < 2) return;
  reviewed.add(change);
  if (made) {
    if (openPanelId() === id) actionToast('There is a newer version.', 'Show', () => void openArtifact(id), 20_000);
    return;
  }
  void openArtifact(id, { review: saved });
}
