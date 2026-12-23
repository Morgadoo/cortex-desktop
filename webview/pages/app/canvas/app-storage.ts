/**
 * The saves of a mini app's `localStorage` (change `app-storage`). The stand-in inside the frame
 * sends what the app holds; the host knows whose it is from the frame, and writes it.
 */
import { invoke, shown } from '../core/call';
import { fileSize } from '../core/format';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, toast } from '../ui/overlay';
import { button } from '../ui/ui';

export { fromOlder, STORAGE_METHOD, saveOf, type Save, type Saved } from './app-storage-protocol';
import { type Saved, Writes } from './app-storage-protocol';

/** The saves of this window on their way. */
export const writes = new Writes();

/**
 * Runs `load` for a copy of app `id` once it can start with everything saved: after the saves of
 * this window on their way, and after the app's own window if that one is closing.
 */
export function whenSaved(id: string, load: () => void) {
  void writes.add(id, invoke('chat_app_window_settled', { id })).catch(() => undefined);
  writes.after(id, load);
}

/** Why a copy is not saving, in the person's words. */
export function problem(saved: Saved): string | null {
  if (saved.outcome === 'stale') return 'This app was saved somewhere else, so this copy is not saving.';
  if (saved.outcome === 'full') return 'This app has no room left to save.';
  if (saved.outcome === 'older') return 'Older version: what you do here is not saved. To keep changes, restore it in History.';
  return null;
}

/** Says beside `frame`, outside the app, that it is not saving; or takes the line away. */
export function showProblem(frame: HTMLIFrameElement, saved: Saved) {
  const text = problem(saved);
  const old = frame.parentElement?.querySelector(':scope > .app-storage-problem');
  if (!text) return old?.remove();
  const reload = button({
    variant: 'secondary',
    size: 'sm',
    icon: 'reset',
    label: 'Reload',
    onClick: () => reloadApp(frame),
  });
  const line = h('div', { class: 'status-line app-storage-problem', role: 'alert' }, h('span', {}, text), saved.outcome === 'stale' ? reload : null);
  old?.remove();
  frame.before(line);
}

const shownNow = (frame: HTMLIFrameElement) => frame.getClientRects().length > 0;

/**
 * The other copies of app `id` that are out of sight while `frame` saves. Call it as the save
 * leaves; call what it returns once the save landed: each copy is loaded again with what is saved
 * now, at once if it is back in view, else when it next is (`live-app.ts`).
 */
export function behind(id: string, frame: HTMLIFrameElement): () => void {
  const copies = [...document.querySelectorAll<HTMLIFrameElement>(`iframe.app-frame[data-app="${CSS.escape(id)}"]`)].filter((copy) => copy !== frame && !shownNow(copy));
  return () => {
    for (const copy of copies) {
      if (shownNow(copy)) reloadApp(copy);
      else copy.dataset.stale = 'yes';
    }
  };
}

/** Loads the app again, with what is saved now. */
export function reloadApp(frame: HTMLIFrameElement) {
  frame.parentElement?.querySelector(':scope > .app-storage-problem')?.remove();
  delete frame.dataset.stale;
  const src = frame.getAttribute('src');
  // Still waiting to load: it will start from what is saved anyway.
  if (src) whenSaved(frame.dataset.app ?? '', () => (frame.src = src));
}

/**
 * "Clear saved data", with how much there is, for the menu of app `id`. While the app has saved
 * nothing it is empty, or says so where the menu has nothing else (`alone`).
 */
export function savedDataItem(id: string, title: string, close: () => void, alone = false): HTMLElement {
  const place = h('div', { class: 'app-saved-data' });
  void invoke<number>('chat_app_storage_size', { id }).then((size) => {
    if (!size) return void (alone && place.append(h('div', { class: 'empty-small' }, 'This app has saved nothing yet.')));
    const clear = async () => {
      close();
      if (!(await confirmDialog('Clear saved data?', `“${title}” will open as new. This cannot be undone.`, 'Clear'))) return;
      await invoke('chat_app_storage_clear', { id }).then(() => {
        for (const frame of document.querySelectorAll<HTMLIFrameElement>(`iframe.app-frame[data-app="${CSS.escape(id)}"]`)) reloadApp(frame);
        toast('Saved data cleared.');
      }, shown);
    };
    place.append(h('button', { class: 'menu-item', on: { click: () => void clear() } }, icon('trash', 16), h('span', {}, 'Clear saved data'), h('small', { class: 'muted no-translate' }, fileSize(size))));
  }, shown);
  return place;
}
