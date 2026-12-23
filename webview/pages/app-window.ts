/**
 * The page of an app's own window: the app in the same sandboxed frame as inside Cortex, so it
 * gets no more access in a window than it has in a chat. It takes the app's saves to the backend,
 * which knows whose they are from the window.
 */
import { tauriInvoke } from '../shared/tauri';
import { appUrl } from './app/canvas/app-files';
import { DOWNLOAD_LIMIT, DOWNLOAD_METHOD, DownloadGate, downloadOf, POINTER_METHOD, releaseFocusFor, watchTyping } from './app/canvas/app-download-protocol';
import { saveOf, type Saved, STORAGE_METHOD } from './app/canvas/app-storage-protocol';
import { sandboxFlags } from './app/canvas/frame-sandbox';
import { bytesToBase64 } from './app/core/format';

document.addEventListener('DOMContentLoaded', () => {
  const query = new URLSearchParams(location.search);
  const frame = document.createElement('iframe');
  frame.sandbox.value = sandboxFlags('app');
  frame.src = appUrl(query.get('id') ?? '');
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
  window.addEventListener('message', (event) => {
    if (event.source !== frame.contentWindow || event.origin !== 'null') return;
    const data = event.data as { method?: unknown; params?: unknown } | null;
    if (data?.method === POINTER_METHOD) releaseFocusFor(frame);
    if (data?.method === DOWNLOAD_METHOD) void offer(data.params);
    const save = data?.method === STORAGE_METHOD ? saveOf(data.params) : null;
    // Sent as it comes, so none is waiting when the window closes.
    if (save) void tauriInvoke<Saved>('chat_app_window_save', { ...save }).then(told, () => undefined);
  });
});
