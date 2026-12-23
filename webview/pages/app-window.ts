/**
 * The page of an app's own window: the app in the same sandboxed frame as inside Cortex, so it
 * gets no more access in a window than it has in a chat. It takes the app's saves to the backend,
 * which knows whose they are from the window.
 */
import { tauriInvoke } from '../shared/tauri';
import { appUrl } from './app/canvas/app-files';
import { saveOf, type Saved, STORAGE_METHOD } from './app/canvas/app-storage-protocol';
import { sandboxFlags } from './app/canvas/frame-sandbox';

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
  // One save at a time, so an older one never lands after a newer one.
  let saving: Promise<void> = Promise.resolve();
  window.addEventListener('message', (event) => {
    if (event.source !== frame.contentWindow || event.origin !== 'null') return;
    const data = event.data as { method?: unknown; params?: unknown } | null;
    const save = data?.method === STORAGE_METHOD ? saveOf(data.params) : null;
    if (save) saving = saving.then(() => tauriInvoke<Saved>('chat_app_window_save', { ...save })).then(told, () => undefined);
  });
});
