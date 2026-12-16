/** A mini app as the page shows it: its sandboxed frame, its code view, its own window. */
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { call, shown } from '../core/call';
import { appFiles, appUrl } from './app-files';

/** Opens an app in a window of its own, beside the main one. */
export function openAppWindow(id: string) {
  void call('chat_open_app_window', { id }).catch(shown);
}

/**
 * A sandboxed frame running a mini app: scripts run, but it has its own origin and no IPC. No
 * `allow-popups`: a new window could carry the app's data to an outside address.
 */
export function appFrame(id: string, version = 0): HTMLIFrameElement {
  return h('iframe', {
    class: 'app-frame',
    src: appUrl(id, version),
    sandbox: 'allow-scripts allow-forms allow-modals',
    title: 'Mini app',
  });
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
