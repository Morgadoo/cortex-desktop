/**
 * The document editor's frame: Tiptap editing one document, inside the sandboxed `/_editor/`
 * page. `scripts/build-webview.mjs` bundles this file as `vendor/editor.js` (global
 * `cortexEditor`); the page's own script calls `cortexEditor.start()`.
 *
 * The frame has no interface text and no buttons: the page draws the toolbar and sends commands
 * (`protocol.ts`). The frame sends back what the toolbar shows and the document as Markdown
 * after each change, so the page always holds the draft even if the frame is reloaded.
 */
import { Editor } from '@tiptap/core';
import { command, toolbarState } from './commands';
import { documentExtensions, fromMarkdown, lossless, roundTrip, splitFrontMatter, toMarkdown } from './markdown';
import { type FromFrame, type ToFrame, toFrame } from './protocol';

/** How long typing pauses before the page is sent the Markdown. */
const CHANGE_DELAY_MS = 150;

/** The document's look, from the app's colours (sent with `load`) so it matches the panel in either theme. */
const STYLE = `
html,body{margin:0;height:100%;background:var(--bg,transparent);color:var(--text,inherit)}
body{font:15px/1.6 system-ui,-apple-system,"Segoe UI",sans-serif}
#doc{min-height:100%;box-sizing:border-box;padding:14px 18px 40vh}
.ProseMirror{outline:none;min-height:60vh;word-wrap:break-word}
.ProseMirror>*:first-child{margin-top:0}
.ProseMirror h1{font-size:1.6em;margin:1em 0 .4em;line-height:1.25}
.ProseMirror h2{font-size:1.3em;margin:1em 0 .4em;line-height:1.3}
.ProseMirror h3{font-size:1.1em;margin:1em 0 .3em}
.ProseMirror h4,.ProseMirror h5,.ProseMirror h6{font-size:1em;margin:1em 0 .3em}
.ProseMirror p{margin:.5em 0}
.ProseMirror a{color:var(--accent,#4f8cff);text-decoration:underline;cursor:text}
.ProseMirror code{font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:.9em;background:var(--code-bg,rgba(127,127,127,.15));border-radius:4px;padding:.1em .3em}
.ProseMirror pre{background:var(--code-bg,rgba(127,127,127,.15));border:1px solid var(--border,rgba(127,127,127,.3));border-radius:8px;padding:10px 12px;overflow-x:auto}
.ProseMirror pre code{background:none;padding:0;font-size:.85em}
.ProseMirror blockquote{margin:.6em 0;padding:0 0 0 12px;border-left:3px solid var(--border,rgba(127,127,127,.4));color:var(--muted,inherit)}
[dir=rtl] .ProseMirror blockquote{padding:0 12px 0 0;border-left:0;border-right:3px solid var(--border,rgba(127,127,127,.4))}
.ProseMirror ul,.ProseMirror ol{padding-inline-start:1.5em;margin:.4em 0}
.ProseMirror li>p{margin:.15em 0}
.ProseMirror ul[data-type=taskList]{list-style:none;padding-inline-start:.3em}
.ProseMirror ul[data-type=taskList] li{display:flex;gap:.5em;align-items:flex-start}
.ProseMirror ul[data-type=taskList] li>label{margin-top:.3em;user-select:none}
.ProseMirror ul[data-type=taskList] li>div{flex:1}
.ProseMirror hr{border:0;border-top:1px solid var(--border,rgba(127,127,127,.4));margin:1.2em 0}
.ProseMirror hr.ProseMirror-selectednode{border-top-color:var(--accent,#4f8cff)}
.ProseMirror img{max-width:100%;height:auto}
.ProseMirror img.ProseMirror-selectednode{outline:2px solid var(--accent,#4f8cff)}
.ProseMirror table{border-collapse:collapse;margin:.6em 0;width:100%;table-layout:fixed}
.ProseMirror th,.ProseMirror td{border:1px solid var(--border,rgba(127,127,127,.4));padding:4px 8px;vertical-align:top;position:relative}
.ProseMirror th{background:var(--code-bg,rgba(127,127,127,.12));font-weight:600;text-align:start}
.ProseMirror th>p,.ProseMirror td>p{margin:0}
.ProseMirror .selectedCell:after{content:"";position:absolute;inset:0;background:var(--accent,#4f8cff);opacity:.15;pointer-events:none}
.ProseMirror ::selection{background:color-mix(in srgb,var(--accent,#4f8cff) 30%,transparent)}
::-webkit-scrollbar{width:10px;height:10px}
::-webkit-scrollbar-track{background:transparent}
::-webkit-scrollbar-thumb{background:color-mix(in srgb,var(--text,#888) 22%,transparent);border-radius:5px}
`;

let editor: Editor | null = null;
/** The front matter of the document being edited, put back in front of every save. */
let front = '';

export function start() {
  const key = new URLSearchParams(location.hash.slice(1)).get('key') ?? '';
  const post = (message: FromFrame) => parent.postMessage({ ...message, editorKey: key }, '*');
  const style = document.createElement('style');
  style.textContent = STYLE;
  document.head.append(style);
  const mount = document.createElement('div');
  mount.id = 'doc';
  document.body.append(mount);

  let timer: ReturnType<typeof setTimeout> | undefined;
  const sendChange = () => {
    clearTimeout(timer);
    timer = undefined;
    if (editor) post({ type: 'change', markdown: toMarkdown(editor.getJSON(), front) });
  };
  const sendState = () => editor && post({ type: 'state', ...toolbarState(editor) });

  const load = (message: Extract<ToFrame, { type: 'load' }>) => {
    const root = document.documentElement;
    for (const [name, value] of Object.entries(message.theme)) root.style.setProperty(name, value);
    root.style.colorScheme = message.dark ? 'dark' : 'light';
    root.dir = message.dir;
    const split = splitFrontMatter(message.markdown);
    front = split.front;
    editor?.destroy();
    editor = new Editor({
      element: mount,
      extensions: documentExtensions(),
      content: fromMarkdown(split.body),
      autofocus: 'start',
      onUpdate: () => {
        clearTimeout(timer);
        timer = setTimeout(sendChange, CHANGE_DELAY_MS);
      },
      onTransaction: sendState,
      onFocus: sendState,
    });
    post({ type: 'loaded', lossless: lossless(message.markdown), normal: roundTrip(message.markdown) });
    sendState();
  };

  window.addEventListener('message', (e) => {
    if (e.source !== parent) return;
    const message = toFrame(e.data, key);
    if (!message) return;
    if (message.type === 'load') return load(message);
    if (!editor) return;
    if (message.type === 'focus') editor.commands.focus();
    else if (message.type === 'flush') sendChange();
    else command(message.id).run(editor, message.href);
  });

  // Ctrl+S and Ctrl+K belong to the page (save, the link box); the rest are Tiptap's own.
  window.addEventListener(
    'keydown',
    (e) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      const k = e.key.toLowerCase();
      if (k === 's' && !e.shiftKey) {
        e.preventDefault();
        sendChange();
        post({ type: 'save' });
      } else if (k === 'k' && !e.shiftKey) {
        e.preventDefault();
        post({ type: 'link' });
      }
    },
    true
  );
  post({ type: 'ready' });
}
