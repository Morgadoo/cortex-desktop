/** Canvas cards in the conversation, their editor, and quoting a selection into the composer. */
import { markdownToolbar } from '../ui/mdformat';
import type { Part } from '../core/api';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { markdown } from '../ui/markdown';
import { modal, toast } from '../ui/overlay';
import { button, iconButton, modalHeader } from '../ui/ui';
import { improveButton } from '../chat/improve';
import { renderSheetCard } from './sheet';
import { invoke, reported, shown } from '../core/call';
import { type AppInfo, codeView, mouseHint } from './app-view';
import { appSlot } from './live-app';
import { cardKey } from './live-app-choice';
import { exportArtifactMenu, openArtifact, reviewChange, textView } from './artifact-panel';
import { htmlCard, previewHtml } from './html-preview';
import { openPanelId } from './side-panel';
import { appPage, shareLink } from './share';
import { plural } from '../core/plural';
import { activity } from '../ui/activity';
import { canvasIssue, canvasSaved, canvasTitle, madeInTurn, undone } from './canvas-state';
import { state } from '../core/state';

interface Canvas {
  id: string;
  conversationId: string;
  title: string;
  language?: string;
  versions: { content: string; author: string; at: string }[];
}

const api = {
  get: (id: string) => invoke<Canvas>('chat_get_canvas', { id }),
  save: (id: string, title: string, content: string) => invoke<Canvas>('chat_save_canvas', { id, title, content }),
  export: (id: string) => invoke<boolean>('chat_export_canvas', { id }),
};

function idOf(part: Extract<Part, { kind: 'tool' }>): string | null {
  if (typeof part.arguments.id === 'string' && part.arguments.id) return part.arguments.id;
  try {
    const out = part.output ? (JSON.parse(part.output) as { id?: string }) : null;
    return out?.id ?? null;
  } catch {
    return null;
  }
}

function viewSwitch(app: AppInfo, body: HTMLElement) {
  const code = iconButton({ icon: 'code', title: 'Code', size: 'sm' });
  const eye = iconButton({ icon: 'eye', title: 'Preview', size: 'sm' });
  const show = (preview: boolean) => {
    eye.classList.toggle('active', preview);
    code.classList.toggle('active', !preview);
    // In preview the card is as high as its slot (`live-app.ts`).
    body.classList.toggle('slotted', preview);
    clear(body, ...(preview ? [mouseHint(app.code), appSlot(app)] : [codeView(app.code)]));
  };
  code.addEventListener('click', () => show(false));
  eye.addEventListener('click', () => show(true));
  show(true);
  return h('div', { class: 'view-switch' }, code, eye);
}

function download(id: string) {
  void reported(api.export(id))
    .then((saved) => saved && toast('App saved.'))
    .catch(shown);
}

/** A mini app the model built: a preview in the reply that opens in the side panel. */
function renderAppCard(part: Extract<Part, { kind: 'tool' }>, live: boolean): HTMLElement {
  const title = canvasSaved(part).title ?? 'App';
  // A multi-file app sends `files`; it is kept as the same bundle the app is stored as.
  const code = Array.isArray(part.arguments.files) ? JSON.stringify({ appFiles: part.arguments.files }) : typeof part.arguments.content === 'string' ? part.arguments.content : '';
  const id = idOf(part);
  let version = 0;
  try {
    version = part.output ? ((JSON.parse(part.output) as { version?: number }).version ?? 0) : 0;
  } catch {
    version = 0;
  }
  const created = typeof part.arguments.id !== 'string' || !part.arguments.id;
  const label = h('div', { class: 'canvas-label' }, live && part.output === null ? 'Building an app…' : created ? 'Created an app' : 'Edited an app');
  if (!id || !part.output) {
    return h('div', { class: 'canvas-step' }, label, h('div', { class: 'canvas-card app-card' }, h('div', { class: 'status-line app-wait' }, activity('tool'), `Building ${title}…`)));
  }
  const app: AppInfo = { id, title, code, version };
  const body = h('div', { class: 'app-body' });
  // An app made from a page in the chat's folder: the call names the page, the store has its code.
  if (!code && typeof part.arguments.page === 'string')
    void api
      .get(id)
      .then((canvas) => {
        app.code = (canvas.versions[version - 1] ?? canvas.versions[canvas.versions.length - 1])?.content ?? '';
        const slot = body.querySelector('.app-slot');
        const hint = slot && !slot.previousElementSibling && mouseHint(app.code);
        if (!hint) return;
        hint.hidden = !slot.classList.contains('chosen');
        slot.before(hint);
      })
      .catch(() => undefined);
  const open = () => void openArtifact(id);
  // Compact: the chip shown while the app is open in the panel.
  const chip = h('button', { class: 'app-chip', on: { click: open } }, h('span', { class: 'app-chip-icon' }, icon('react', 22)), h('span', {}, h('strong', {}, title), h('small', {}, 'App')));
  const save = iconButton({ icon: 'download', title: 'Download as a web page', size: 'sm' });
  save.addEventListener('click', () => download(id));
  const shared = iconButton({ icon: 'link', title: 'Share a link on your network', size: 'sm' });
  shared.addEventListener('click', () => void shareLink(title, appPage(app.code, title), true));
  const expand = h('button', { class: 'canvas-expand app-open', on: { click: open } }, icon('expand', 16), 'Open app');
  const card = h(
    'div',
    { class: `canvas-card app-card${openPanelId() === id ? ' compact' : ''}`, 'data-canvas': id },
    chip,
    h('div', { class: 'canvas-head' }, icon('react', 16), h('span', { class: 'canvas-title' }, title), h('span', { class: 'spacer' }), viewSwitch(app, body), shared, save),
    body,
    needsInternet(part.output) ? h('div', { class: 'status-line' }, 'Part of this app needs the internet, so it may not work here.') : null,
    expand
  );
  // An app made from a page in the chat's folder: the call names the page, the store has its code.
  const fromPage = !code && typeof part.arguments.page === 'string';
  if (fromPage || version > 1)
    void api
      .get(id)
      .then((canvas) => {
        if (fromPage) app.code = canvas.versions[canvas.versions.length - 1]?.content ?? '';
        if (undone(canvas.versions, version)) card.replaceWith(undoneLine(id, version));
      })
      .catch(() => undefined);
  return h('div', { class: 'canvas-step' }, label, card);
}

/** In place of the preview of a version that is no longer in use: running it would show what was taken back. */
function undoneLine(id: string, version: number): HTMLElement {
  return h('div', { class: 'status-line', 'data-undone': cardKey({ id, version }) }, 'This change was undone.');
}

/** Whether the save said that the app loads code from the internet. */
function needsInternet(output: string): boolean {
  try {
    return Array.isArray((JSON.parse(output) as { needsInternet?: unknown }).needsInternet);
  } catch {
    return false;
  }
}

/** How many targeted edits a call sends (some models send the list as a JSON string); null for a call that writes the whole canvas. */
export function editCount(args: Record<string, unknown>): number | null {
  let edits = args.edits;
  if (typeof edits === 'string') {
    try {
      edits = JSON.parse(edits);
    } catch {
      return null;
    }
  }
  return Array.isArray(edits) && edits.length ? edits.length : null;
}

/**
 * A call that changed part of a canvas with `edits`. It carries no full text, so the card loads
 * the version that call saved and draws it with the card of the canvas's kind.
 */
function renderEditCard(part: Extract<Part, { kind: 'tool' }>, count: number): HTMLElement {
  let out: { title?: string; kind?: string; version?: number } = {};
  try {
    out = part.output ? (JSON.parse(part.output) as typeof out) : {};
  } catch {
    out = {};
  }
  const id = idOf(part);
  const done = part.output !== null;
  const label = (title: string) => h('div', { class: 'canvas-label' }, done ? `Edited ${title}` : `Editing ${title}…`, done ? h('small', { class: 'canvas-edit-count' }, plural(count, { one: '{0} change', other: '{0} changes' })) : null);
  const named = canvasTitle(part.arguments.title) ?? canvasTitle(out.title);
  const step = h('div', { class: 'canvas-step' }, label(named ?? 'Canvas'));
  if (!id) return step;
  void api
    .get(id)
    .then((canvas) => {
      const title = named ?? canvas.title;
      if (!done || !out.version) return step.replaceChildren(label(title));
      // The version this call saved; later ones may have followed it.
      const saved = canvas.versions[Math.min(out.version, canvas.versions.length) - 1];
      if (!saved) return step.replaceChildren(label(title));
      if (undone(canvas.versions, out.version)) return step.replaceChildren(label(title), undoneLine(id, out.version));
      const card = renderCanvasCard({ ...part, arguments: { id, kind: out.kind ?? 'document', title, content: saved.content, language: canvas.language ?? '' } }, false);
      card.querySelector('.canvas-label')?.replaceWith(label(title));
      step.replaceChildren(...Array.from(card.childNodes));
    })
    .catch(() => undefined);
  return step;
}

/**
 * A call that changed an existing artifact, finished in the turn being shown live: the panel opens
 * for its review, with Accept and Undo. A chat drawn again later does not reopen it. An artifact
 * the same turn made is not put up for review: the person had no version of it before.
 */
function reviewIfChanged(part: Extract<Part, { kind: 'tool' }>, live: boolean) {
  const id = typeof part.arguments.id === 'string' ? part.arguments.id : '';
  if (!live || !id || part.output === null || part.isError) return;
  try {
    const version = (JSON.parse(part.output) as { version?: number }).version ?? 0;
    const made = [...state.live.values()].some((turn) => madeInTurn(turn.parts, id));
    reviewChange(id, version, made);
  } catch {
    // Not a canvas result: nothing to review.
  }
}

/**
 * A canvas the model created or updated, shown as a card in the reply. The card names its
 * artifact (`data-artifact-id`), so "Ask about this" knows where a selection comes from.
 */
export function renderCanvasCard(part: Extract<Part, { kind: 'tool' }>, live: boolean): HTMLElement {
  const issue = canvasIssue(part, live);
  if (issue !== null) return h('div', { class: 'error-card', role: 'status' }, icon('close', 16), h('div', { class: 'grow' }, h('strong', {}, 'Artifact not saved'), issue ? h('div', {}, issue) : null));
  const card = canvasCard(part, live);
  const id = idOf(part);
  if (id) card.dataset.artifactId = id;
  return card;
}

function canvasCard(part: Extract<Part, { kind: 'tool' }>, live: boolean): HTMLElement {
  reviewIfChanged(part, live);
  const edits = editCount(part.arguments);
  if (edits) return renderEditCard(part, edits);
  const saved = canvasSaved(part);
  const { kind, language } = saved;
  if (kind === 'app') return renderAppCard(part, live);
  if (kind === 'sheet') return renderSheetCard(part, live, (id) => void openArtifact(id));
  const writing = live && part.output === null;
  // A rewrite that has not said what it rewrites: nothing to draw it as yet.
  if (!kind && writing) return h('div', { class: 'canvas-step' }, h('div', { class: 'canvas-label' }, 'Writing a canvas…'), h('div', { class: 'canvas-card' }, h('div', { class: 'status-line' }, activity('tool'))));
  const created = typeof part.arguments.id !== 'string' || !part.arguments.id;
  let title = saved.title ?? 'Untitled';
  let content = typeof part.arguments.content === 'string' ? part.arguments.content : '';
  const body = h('div', { class: 'markdown canvas-body' });
  body.append(textView(kind ?? 'document', content, language));
  const titleEl = h('span', { class: 'canvas-title' }, title);
  const card = h('div', { class: 'canvas-card' });

  const copy = button({ variant: 'subtle', size: 'sm', icon: 'copy', label: 'Copy', title: 'Copy' });
  copy.addEventListener('click', () => {
    void navigator.clipboard.writeText(content);
    toast('Canvas copied.');
  });
  // A document offers what the panel offers (Print, Word, PDF), under a word.
  const download = kind === 'document' ? button({ variant: 'subtle', size: 'sm', icon: 'download', label: 'Export', title: 'Export' }) : iconButton({ icon: 'download', title: 'Download', size: 'sm' });
  download.addEventListener('click', () => {
    const id = idOf(part);
    if (id && kind === 'document') void exportArtifactMenu(download, id);
    else if (id)
      void reported(api.export(id))
        .then((saved) => saved && toast('Canvas saved.'))
        .catch(shown);
  });
  const edit = button({ variant: 'subtle', size: 'sm', icon: 'edit', label: 'Edit', title: 'Edit' });
  edit.addEventListener('click', async () => {
    const id = idOf(part);
    if (!id) return;
    // A document is edited with formatting in the panel; the Markdown modal is for when there is no panel.
    if (kind === 'document' && (await openArtifact(id, { edit: true }))) return;
    // Edit the newest version, which may hold the user's or a later reply's changes.
    const latest = await api.get(id).catch(() => null);
    const current = latest?.versions[latest.versions.length - 1]?.content ?? content;
    void openEditor(id, latest?.title ?? title, current, async (newTitle, newContent) => {
      const saved = await api.save(id, newTitle, newContent);
      title = saved.title;
      content = newContent;
      titleEl.textContent = title;
      body.replaceChildren(textView(kind ?? 'document', content, language));
      toast('Saved. The assistant sees your edit on its next reply.');
    });
  });
  // History and changes live in the artifact panel, the same for every type.
  const history = button({ variant: 'subtle', size: 'sm', icon: 'clock', label: 'History', title: 'Versions and changes' });
  history.addEventListener('click', () => {
    const id = idOf(part);
    if (id) void openArtifact(id, { history: true });
  });
  const open = iconButton({ icon: 'expand', title: 'Open in the panel', size: 'sm' });
  open.addEventListener('click', () => {
    const id = idOf(part);
    if (id) void openArtifact(id);
  });
  const expand = h('button', { class: 'canvas-expand' }, 'Expand');
  expand.addEventListener('click', () => {
    const open = card.classList.toggle('expanded');
    expand.textContent = open ? 'Collapse' : 'Expand';
  });

  // Preview or the Markdown source, as the user chooses.
  const previewBtn = iconButton({ icon: 'eye', title: 'Preview', size: 'sm', active: true });
  const codeBtn = iconButton({ icon: 'code', title: 'Markdown source', size: 'sm' });
  const showSource = (source: boolean) => {
    previewBtn.classList.toggle('active', !source);
    codeBtn.classList.toggle('active', source);
    body.replaceChildren(source ? h('pre', { class: 'step-pre canvas-source' }, content) : textView(kind ?? 'document', content, language));
  };
  previewBtn.addEventListener('click', () => showSource(false));
  codeBtn.addEventListener('click', () => showSource(true));
  if (!writing && !part.isError && (language.toLowerCase() === 'html' || /\.html?$/i.test(title))) card.append(htmlCard(title, () => previewHtml(content, title)));
  card.append(
    h('div', { class: 'canvas-head' }, icon('file', 16), titleEl, h('div', { class: 'view-switch' }, previewBtn, codeBtn), h('span', { class: 'spacer' }), writing ? activity('tool') : null, history, edit, copy, download, open),
    body,
    expand
  );
  return h('div', { class: 'canvas-step' }, h('div', { class: 'canvas-label' }, writing ? 'Writing a canvas…' : created ? 'Created a canvas' : 'Edited a canvas'), card);
}

function openEditor(id: string, title: string, content: string, onSave: (title: string, content: string) => Promise<void>): Promise<void> {
  return modal((close) => {
    const titleInput = h('input', { class: 'input canvas-title-input', value: title });
    const area = h('textarea', { class: 'input textarea mono canvas-editor' });
    area.value = content;
    const preview = h('div', { class: 'markdown canvas-preview' });
    const renderPreview = () => preview.replaceChildren(markdown(area.value));
    area.addEventListener('input', renderPreview);
    renderPreview();
    const save = async () => {
      try {
        await reported(onSave(titleInput.value, area.value));
        close();
      } catch {
        // Already shown.
      }
    };
    area.addEventListener('keydown', (e) => {
      if ((e.ctrlKey || e.metaKey) && e.key === 's') {
        e.preventDefault();
        void save();
      }
    });
    return h(
      'div',
      { class: 'canvas-modal' },
      modalHeader(titleInput, close),
      markdownToolbar(area, renderPreview),
      h('div', { class: 'canvas-split' }, area, preview),
      h(
        'div',
        { class: 'dialog-actions canvas-actions' },
        improveButton(area, renderPreview, id),
        h('span', { class: 'hint' }, 'Markdown · Ctrl+S saves a new version'),
        h('span', { class: 'spacer' }),
        h('button', { class: 'btn btn-secondary', on: { click: close } }, 'Cancel'),
        h('button', { class: 'btn btn-primary', on: { click: () => void save() } }, 'Save')
      )
    );
  }, true);
}

/**
 * Selecting text in the conversation offers "Ask about this", which quotes the selection into
 * the composer. `scope` is the scrolling transcript. `onAsk` is also told the artifact the
 * selection is in, when it is in a canvas card, so a confidential one is not quoted (R5.10).
 */
export function enableAskAboutSelection(scope: HTMLElement, onAsk: (quote: string, artifactId: string | null) => void) {
  let button: HTMLElement | null = null;
  const hide = () => {
    button?.remove();
    button = null;
  };
  scope.addEventListener('mouseup', () => {
    setTimeout(() => {
      const selection = window.getSelection();
      const text = selection?.toString().trim() ?? '';
      if (!selection || selection.rangeCount === 0 || text.length < 3 || !scope.contains(selection.anchorNode)) {
        hide();
        return;
      }
      const rect = selection.getRangeAt(0).getBoundingClientRect();
      hide();
      button = h('button', { class: 'ask-about' }, icon('send', 14), 'Ask about this');
      button.style.left = `${Math.max(8, rect.left)}px`;
      button.style.top = `${Math.max(8, rect.top - 40)}px`;
      button.addEventListener('mousedown', (e) => {
        e.preventDefault();
        const from = selection.anchorNode instanceof Element ? selection.anchorNode : selection.anchorNode?.parentElement;
        onAsk(text, from?.closest<HTMLElement>('[data-artifact-id]')?.dataset.artifactId ?? null);
        selection.removeAllRanges();
        hide();
      });
      document.body.append(button);
    });
  });
  scope.addEventListener('scroll', hide);
  document.addEventListener('mousedown', (e) => {
    if (button && e.target !== button && !button.contains(e.target as Node)) hide();
  });
}
