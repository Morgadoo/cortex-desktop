/**
 * A mini app as the page shows it: its sandboxed frame, its code view, its own window. Each frame
 * is registered with the host bridge (`app-bridge.ts`), which answers the app's requests for the
 * Rápido model (R5.10) and its Ligações (R6.10) when the person allows them; an MCP server's
 * interface (`mcp-view.ts`) runs in the same frame and is registered as a view.
 */
import { offerDownload } from './app-download';
import { releaseFocusFor, watchTyping } from './app-download-protocol';
import { behind, fromOlder, type Saved, saveOf, showProblem, whenSaved, writes } from './app-storage';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog } from '../ui/overlay';
import { call, invoke, shown } from '../core/call';
import { appFiles, appUrl } from './app-files';
import { capturesMouse, sandboxFlags } from './frame-sandbox';
import { type AppAnswer, AppBridge, type ConnectionAnswer } from './app-bridge';
import type { ViewSession } from './view-protocol';
import { watchAppApprovals } from './app-approvals';

/** The main window's one bridge, listening from the first app frame on. */
let bridge: AppBridge | null = null;

function appBridge(): AppBridge {
  if (bridge) return bridge;
  const made = new AppBridge({
    appModel: (app, text, maxTokens) => invoke<AppAnswer>('chat_app_model', { ...app, text, maxTokens }),
    grant: (app, capability) => invoke<void>('chat_app_grant', { ...app, capability }),
    ask: (title) =>
      confirmDialog(
        'Let this app use the model?',
        [`“${title}” wants to ask the Rápido model for text.`, 'What it sends can include the data in the app.', 'Your answer also holds for later versions of the app that ask for the same.'],
        'Allow',
        false,
        'Don’t allow'
      ),
    appConnection: (app, connection, name, args) => invoke<ConnectionAnswer>('chat_app_connection_call', { ...app, connection, name, arguments: args }),
    askConnection: (title, label) =>
      confirmDialog(
        'Let this app use a connection?',
        [`“${title}” wants to use “${label}”.`, 'It can call the tools of this connection; a call that could change something asks you first.', 'Your answer also holds for later versions of the app that ask for the same.'],
        'Allow',
        false,
        'Don’t allow'
      ),
    viewCall: (token, conversationId, name, args) => invoke<unknown>('chat_mcp_view_call', { token, conversationId, name, arguments: args }),
    storage: keepSaved,
    download: offerDownload,
    pointer: (source) => {
      const frame = [...document.querySelectorAll<HTMLIFrameElement>('iframe.app-frame')].find((f) => f.contentWindow === source);
      if (frame) releaseFocusFor(frame);
    },
  });
  window.addEventListener('message', (event) => void made.handle(event));
  watchTyping();
  watchAppApprovals();
  bridge = made;
  return made;
}

/**
 * Writes what a frame of app `id` holds in its `localStorage` (change `app-storage`). Each save is
 * sent as it comes, so none is waiting when the window closes; its sequence keeps their order.
 */
async function keepSaved(id: string, source: unknown, params: unknown): Promise<void> {
  const save = saveOf(params);
  const frame = [...document.querySelectorAll<HTMLIFrameElement>('iframe.app-frame')].find((f) => f.contentWindow === source);
  if (frame && fromOlder(params)) showProblem(frame, { outcome: 'older' });
  if (!save) return;
  const others = frame && behind(id, frame);
  try {
    const saved = await writes.add(id, invoke<Saved>('chat_app_storage_save', { id, ...save }));
    if (!frame) return;
    if (saved.outcome === 'saved') others?.();
    showProblem(frame, saved);
  } catch {
    shown();
  }
}

/** The sandboxed frame mini apps and MCP interfaces run in (`frame-sandbox.ts` says what it may do). */
function sandboxedFrame(kind: 'app' | 'view', src: string | null, title: string): HTMLIFrameElement {
  return h('iframe', { class: 'app-frame', src, sandbox: sandboxFlags(kind), title });
}

/**
 * The line shown beside an app that captures the mouse: the engine says nothing itself. It stands
 * outside the frame, where the app cannot remove or restyle it.
 */
export function mouseHint(code: string): HTMLElement | null {
  return capturesMouse(code) ? h('div', { class: 'status-line app-mouse-hint' }, 'Press Esc to get your mouse back.') : null;
}

/** The address of an MCP server's interface, by its token (`chat/toolkit/mcp_views.rs`). */
function viewUrl(token: string): string {
  const windows = navigator.userAgent.includes('Windows');
  return `${windows ? 'http://cortexapp.localhost' : 'cortexapp://localhost'}/_mcp/${encodeURIComponent(token)}/`;
}

/**
 * A frame showing an MCP server's interface, registered with the bridge as a view. An interface
 * is one page: if it loads another (it navigated itself), the bridge stops answering it and the
 * frame goes, so a page from elsewhere never speaks as the server's.
 */
export function mcpViewFrame(session: ViewSession): HTMLIFrameElement {
  const frame = sandboxedFrame('view', viewUrl(session.token), 'MCP interface');
  frame.classList.add('mcp-view-frame');
  const made = appBridge();
  made.registerView(frame, session);
  let loads = 0;
  frame.addEventListener('load', () => {
    loads += 1;
    if (loads < 2) return;
    made.forget(frame);
    frame.replaceWith(h('div', { class: 'status-line' }, 'This interface left its page, so it was closed.'));
  });
  return frame;
}

/** Told to the page when an app got a window of its own or lost it (`live-app.ts`). */
export const APP_WINDOW_CHANGED = 'cortex:app-window';

/** Opens an app in a window of its own, beside the main one. */
export function openAppWindow(id: string) {
  writes.after(id, () => void call('chat_open_app_window', { id }).catch(shown));
}

/**
 * A sandboxed frame running a mini app, registered with the bridge as the version it shows. Without
 * a `version` it is the current one, asked for first: a permission is for the version that runs.
 */
export function appFrame(id: string, version = 0): HTMLIFrameElement {
  const frame = sandboxedFrame('app', null, 'Mini app');
  frame.dataset.app = id;
  const start = (running: number) => {
    appBridge().register(frame, { id, version: running });
    // In the path, not only the query: a multi-file app's own links must stay in that version.
    const url = appUrl(`${id}@${running}`, running);
    // A copy starts from what is saved, so after the saves of the other copies still on their way.
    whenSaved(id, () => (frame.src = url));
  };
  if (version) start(version);
  else void invoke<{ versions: unknown[] }>('chat_get_canvas', { id }).then((app) => start(app.versions.length), shown);
  return frame;
}

export interface AppInfo {
  id: string;
  title: string;
  code: string;
  version: number;
}

/** An app's code as text to copy: one file as it is, several each under its path. */
export function appCodeText(code: string): string {
  const files = appFiles(code);
  return files ? files.map((f) => `// ${f.path}\n${f.content}`).join('\n\n') : code;
}

/** The code view: the file list and the chosen file for a multi-file app, else the page. */
export function codeView(code: string): HTMLElement {
  const files = appFiles(code);
  if (!files) return h('pre', { class: 'step-pre app-code', 'data-syntax': 'html' }, code);
  const pre = h('pre', { class: 'step-pre app-code' });
  const list = h('div', { class: 'app-file-list' });
  const pick = (i: number) => {
    pre.replaceChildren(h('span', { 'data-syntax': files[i]!.path }, files[i]!.content));
    list.querySelectorAll('button').forEach((b, j) => b.classList.toggle('active', i === j));
  };
  files.forEach((f, i) => list.append(h('button', { class: 'app-file', title: f.path, on: { click: () => pick(i) } }, icon('file', 13), h('span', {}, f.path))));
  pick(0);
  return h('div', { class: 'app-code-files' }, list, pre);
}
