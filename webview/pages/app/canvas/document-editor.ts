/**
 * The document editor as the panel shows it: the formatting toolbar, drawn by the page from the
 * command table (so it is translated and themed like the rest of the app), above the sandboxed
 * `/_editor/` frame where Tiptap edits the document (`editor/frame.ts`). The page and the frame
 * talk only through `editor/protocol.ts`.
 *
 * The page keeps the draft (`DocumentDraft`): the frame sends the Markdown after each change, so
 * when the side panel moves the frame (a tab switch reloads it), the frame is given the draft
 * again and nothing typed is lost.
 */
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { popover, toast } from '../ui/overlay';
import { button } from '../ui/ui';
import { appUrl } from './app-files';
import { type Command, COMMANDS, type CommandId } from './editor/commands';
import type { DocumentDraft } from './editor/draft';
import { type FromFrame, fromFrame, safeHref, type Theme, type ToFrame } from './editor/protocol';
import { pageTheme } from './diagrams';

/** The app's colours the editor paints with: the frame's name for each, and the app's. */
const THEME_VARS: [string, string][] = [
  ['--bg', '--bg-elevated'],
  ['--text', '--text'],
  ['--muted', '--text-secondary'],
  ['--border', '--border'],
  ['--accent', '--accent'],
  ['--code-bg', '--bg-code'],
];

function theme(): Theme {
  const style = getComputedStyle(document.documentElement);
  const out: Theme = {};
  for (const [name, app] of THEME_VARS) {
    const value = style.getPropertyValue(app).trim();
    if (value) out[name] = value;
  }
  return out;
}

/** The open editors' message handlers, by frame key. */
const handlers = new Map<string, (message: FromFrame, source: MessageEventSource | null) => void>();
let counter = 0;

window.addEventListener('message', (e) => {
  const key = (e.data as { editorKey?: unknown } | null)?.editorKey;
  if (typeof key !== 'string') return;
  const handle = handlers.get(key);
  const message = handle ? fromFrame(e.data, key) : null;
  if (handle && message) handle(message, e.source);
});

export interface DocumentEditor {
  /** The toolbar, the notice and the frame. */
  element: HTMLElement;
  /** The latest Markdown from the frame, asked for now so a change still being typed is in it. */
  flush: () => Promise<string>;
  /** Gives the editor keyboard focus. */
  focus: () => void;
  /** Stops listening to the frame; the element can be dropped. */
  close: () => void;
}

export interface EditorOptions {
  draft: DocumentDraft;
  /** Ctrl+S in the editor. */
  onSave: () => void;
  /** The notice's "Edit the source". */
  onSource: () => void;
}

/** A toolbar button from the command table; it keeps the selection in the frame. */
function toolButton(c: Command, run: () => void): HTMLButtonElement {
  const face = c.icon ? icon(c.icon, 16) : h('span', { class: 'no-translate' }, c.text);
  const el = h('button', { type: 'button', class: `md-btn doc-tool doc-tool-${c.id}`, title: c.title, 'aria-label': c.title, 'aria-pressed': 'false' }, face);
  el.addEventListener('mousedown', (e) => e.preventDefault());
  el.addEventListener('click', run);
  return el;
}

/** The formatting editor for `draft`, in its frame. */
export function documentEditor(opts: EditorOptions): DocumentEditor {
  const { draft } = opts;
  const key = String(++counter);
  const frame = h('iframe', { class: 'doc-editor-frame', sandbox: 'allow-scripts', title: 'Document editor', src: `${appUrl('_editor')}#key=${key}` });
  const send = (message: ToFrame) => frame.contentWindow?.postMessage({ ...message, editorKey: key }, '*');
  let current = { active: [] as CommandId[], disabled: [] as CommandId[], inTable: false, link: '' };
  const waiting: ((markdown: string) => void)[] = [];

  const askLink = () => {
    const anchor = buttons.get('link')!;
    const input = h('input', { class: 'input', type: 'url', placeholder: 'https://', value: current.link, 'aria-label': 'Link address' });
    const apply = (href: string) => {
      if (href && !safeHref(href)) {
        toast('Use a web or email address.');
        return;
      }
      close();
      send({ type: 'command', id: 'link', href: href ? (safeHref(href) ?? '') : '' });
    };
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        apply(input.value);
      } else if (e.key === 'Escape') {
        close();
        send({ type: 'focus' });
      }
    });
    const close = popover(
      anchor,
      h(
        'div',
        { class: 'doc-link-box' },
        input,
        h(
          'div',
          { class: 'dialog-actions' },
          current.link ? button({ variant: 'subtle', size: 'sm', label: 'Remove link', onClick: () => apply('') }) : null,
          button({ variant: 'primary', size: 'sm', label: 'Apply', onClick: () => apply(input.value) })
        )
      )
    );
    input.focus();
    input.select();
  };

  const buttons = new Map<CommandId, HTMLButtonElement>();
  const groups = new Map<string, HTMLElement>();
  for (const c of COMMANDS) {
    const el = toolButton(c, () => (c.id === 'link' ? askLink() : send({ type: 'command', id: c.id })));
    buttons.set(c.id, el);
    let group = groups.get(c.group);
    if (!group) {
      group = h('div', { class: `doc-tool-group group-${c.group}`, role: 'group' });
      groups.set(c.group, group);
    }
    group.append(el);
  }
  const tableTools = groups.get('table')!;
  tableTools.hidden = true;
  const toolbar = h('div', { class: 'md-toolbar doc-toolbar', role: 'toolbar', 'aria-label': 'Formatting' }, [...groups.values()]);

  const showState = () => {
    for (const [id, el] of buttons) {
      const on = current.active.includes(id);
      el.classList.toggle('active', on);
      el.setAttribute('aria-pressed', String(on));
      el.disabled = current.disabled.includes(id);
    }
    tableTools.hidden = !current.inTable;
  };

  const notice = h(
    'div',
    { class: 'doc-editor-notice', hidden: true },
    h('span', {}, 'Some parts of this document, such as HTML, change when edited here. To keep them, edit the source.'),
    button({ variant: 'subtle', size: 'sm', label: 'Edit the source', onClick: opts.onSource })
  );

  handlers.set(key, (message, source) => {
    // Only this editor's own frame, in the document it shows now, is listened to.
    if (!frame.isConnected) return;
    if (source !== frame.contentWindow) return;
    switch (message.type) {
      case 'ready':
        // A first start, or the frame reloaded after a move: either way it gets the draft.
        return send({ type: 'load', markdown: draft.markdown, theme: theme(), dark: pageTheme() === 'dark', dir: document.documentElement.dir === 'rtl' ? 'rtl' : 'ltr' });
      case 'loaded':
        draft.loaded(message.normal, message.lossless);
        notice.hidden = draft.lossless;
        return;
      case 'state':
        current = message;
        return showState();
      case 'change':
        draft.markdown = message.markdown;
        for (const done of waiting.splice(0)) done(message.markdown);
        return;
      case 'save':
        return opts.onSave();
      case 'link':
        return askLink();
    }
  });

  const flush = () =>
    new Promise<string>((resolve) => {
      if (!frame.contentWindow || !frame.isConnected) return resolve(draft.markdown);
      waiting.push(resolve);
      send({ type: 'flush' });
      // A frame that does not answer (it failed to start) leaves the draft as it was.
      setTimeout(() => {
        const at = waiting.indexOf(resolve);
        if (at >= 0) waiting.splice(at, 1);
        resolve(draft.markdown);
      }, 800);
    });

  showState();
  return {
    element: h('div', { class: 'doc-editor' }, notice, toolbar, frame),
    flush,
    focus: () => send({ type: 'focus' }),
    close: () => handlers.delete(key),
  };
}
