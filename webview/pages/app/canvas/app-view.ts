/**
 * A mini app as the page shows it: its sandboxed frame, its code view, its own window. Each frame
 * is registered with the model bridge (`app-bridge.ts`, R5.10), which answers the app's requests
 * for the Rápido model when the person allows it.
 */
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog } from '../ui/overlay';
import { call, invoke, shown } from '../core/call';
import { appFiles, appUrl } from './app-files';
import { type AppAnswer, AppBridge } from './app-bridge';

/** The main window's one bridge, listening from the first app frame on. */
let bridge: AppBridge | null = null;

function appBridge(): AppBridge {
  if (bridge) return bridge;
  const made = new AppBridge({
    appModel: (id, text, maxTokens) => invoke<AppAnswer>('chat_app_model', { id, text, maxTokens }),
    grant: (id) => invoke<void>('chat_app_grant', { id }),
    ask: (title) => confirmDialog('Let this app use the model?', [`“${title}” wants to ask the Rápido model for text.`, 'What it sends can include the data in the app.'], 'Allow', false, 'Don’t allow'),
  });
  window.addEventListener('message', (event) => void made.handle(event));
  bridge = made;
  return made;
}

/** Opens an app in a window of its own, beside the main one. */
export function openAppWindow(id: string) {
  void call('chat_open_app_window', { id }).catch(shown);
}

/**
 * A sandboxed frame running a mini app: scripts run, but it has its own origin and no IPC. No
 * `allow-popups`: a new window could carry the app's data to an outside address.
 */
export function appFrame(id: string, version = 0): HTMLIFrameElement {
  const frame = h('iframe', {
    class: 'app-frame',
    src: appUrl(id, version),
    sandbox: 'allow-scripts allow-forms allow-modals',
    title: 'Mini app',
  });
  appBridge().register(frame, id);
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
  if (!files) return h('pre', { class: 'step-pre app-code' }, code);
  const pre = h('pre', { class: 'step-pre app-code' });
  const list = h('div', { class: 'app-file-list' });
  const pick = (i: number) => {
    pre.textContent = files[i]!.content;
    list.querySelectorAll('button').forEach((b, j) => b.classList.toggle('active', i === j));
  };
  files.forEach((f, i) => list.append(h('button', { class: 'app-file', title: f.path, on: { click: () => pick(i) } }, icon('file', 13), h('span', {}, f.path))));
  pick(0);
  return h('div', { class: 'app-code-files' }, list, pre);
}
