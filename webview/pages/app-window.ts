/**
 * The page of an app's own window: the app in the same sandboxed frame as inside Cortex, so it
 * gets no more access in a window than it has in a chat. It takes the app's saves to the backend,
 * which knows whose they are from the window.
 */
import { tauriInvoke } from '../shared/tauri';
import { appUrl } from './app/canvas/app-files';
import { DOWNLOAD_LIMIT, DOWNLOAD_METHOD, DownloadGate, downloadOf, POINTER_METHOD, releaseFocusFor, watchTyping } from './app/canvas/app-download-protocol';
import { FLUSH_METHOD, FLUSHED_METHOD, saveOf, type Saved, STORAGE_METHOD, Writes } from './app/canvas/app-storage-protocol';
import { sandboxFlags } from './app/canvas/frame-sandbox';
import { bytesToBase64 } from './app/core/format';

declare global {
  interface Window {
    /** Called by Cortex when the person closes the window, which is hidden by then (app_windows.rs). */
    cortexClosing?: () => void;
  }
}

document.addEventListener('DOMContentLoaded', () => {
  const query = new URLSearchParams(location.search);
  const frame = document.createElement('iframe');
  frame.sandbox.value = sandboxFlags('app');
  const id = query.get('id') ?? '';
  frame.src = appUrl(id);
  const hint = query.get('hint');
  if (hint) document.body.append(Object.assign(document.createElement('p'), { textContent: hint }));
  document.body.append(frame);
  // The words come translated in the address: this page has no translator of its own.
  const problem = document.createElement('p');
  problem.hidden = true;
  problem.setAttribute('role', 'alert');
  const reload = Object.assign(document.createElement('button'), { type: 'button', textContent: query.get('reload') ?? '' });
  reload.addEventListener('click', () => {
    problem.hidden = true;
    frame.src = frame.getAttribute('src') ?? '';
  });
  const told = (saved: Saved) => {
    if (saved.outcome === 'saved') return;
    problem.replaceChildren(`${query.get(saved.outcome) ?? ''} `, ...(saved.outcome === 'stale' ? [reload] : []));
    problem.hidden = false;
  };
  frame.before(problem);
  watchTyping();
  const gate = new DownloadGate();
  const offer = async (params: unknown) => {
    const file = downloadOf(params);
    if (!file || file.bytes.byteLength > DOWNLOAD_LIMIT || document.activeElement !== frame || !gate.take()) return;
    await tauriInvoke('chat_app_window_download', { name: file.name, data: bytesToBase64(new Uint8Array(file.bytes)) }).catch(() => undefined);
    gate.done();
  };
  const writes = new Writes();
  let asked = 0;
  let answered = 0;
  window.cortexClosing = () => {
    asked += 1;
    frame.contentWindow?.postMessage({ jsonrpc: '2.0', method: FLUSH_METHOD }, '*');
  };
  window.addEventListener('message', (event) => {
    if (event.source !== frame.contentWindow || event.origin !== 'null') return;
    const data = event.data as { method?: unknown; params?: unknown } | null;
    if (data?.method === POINTER_METHOD) releaseFocusFor(frame);
    if (data?.method === DOWNLOAD_METHOD) void offer(data.params);
    const save = data?.method === STORAGE_METHOD ? saveOf(data.params) : null;
    // Sent as it comes, so that closing the window waits for as little as can be.
    if (save) void writes.add(id, tauriInvoke<Saved>('chat_app_window_save', { ...save })).then(told, () => undefined);
    // Only the answer to the last question counts, and after it what is still being written.
    if (data?.method === FLUSHED_METHOD && (answered += 1) === asked) writes.after(id, () => void tauriInvoke('chat_app_window_saved').catch(() => undefined));
  });
});
