/** What the download script in an app's frame sends, for both pages that host one. */

/** The message the script sends (`chat/toolkit/canvas/downloads.js`). */
export const DOWNLOAD_METHOD = 'cortex/download';

/** The largest file an app may offer (`chat/toolkit/canvas/downloads.rs`). */
export const DOWNLOAD_LIMIT = 25 * 1024 * 1024;

export interface Download {
  name: string;
  bytes: ArrayBuffer;
}

/** The file a message offers; null when it is not one. */
export function downloadOf(params: unknown): Download | null {
  const p = params as Partial<Download> | null;
  if (!p || typeof p.name !== 'string' || !(p.bytes instanceof ArrayBuffer)) return null;
  return { name: p.name, bytes: p.bytes };
}

/** Whether a real click in this page or its frames is recent; a script cannot fake it. */
export const clickedNow = () => navigator.userActivation?.isActive ?? false;

/** What the host remembers between offers: a dialog open, and a click already used. */
export class DownloadGate {
  private busy = false;
  private used = false;

  constructor(private readonly active: () => boolean = clickedNow) {}

  /** Whether an offer may open a dialog now; then `done` must follow. */
  take(): boolean {
    if (this.busy || this.used || !this.active()) return false;
    this.busy = true;
    return true;
  }

  /** The dialog closed: the click that opened it opens no other. */
  done(wait: (check: () => void) => void = (check) => void setTimeout(check, 250)) {
    this.busy = false;
    this.used = true;
    const expire = () => {
      if (this.active()) wait(expire);
      else this.used = false;
    };
    expire();
  }
}

/** The script says the pointer is over its app. */
export const POINTER_METHOD = 'cortex/pointer';

let typedAt = Number.NEGATIVE_INFINITY;

/**
 * A press on a button inside a frame leaves the focus where it was in this page, so the focus
 * is let go while the pointer is over the app, and given back if it leaves without a press. An app
 * can send the message by itself: it gains nothing, as only a press moves the focus into it.
 */
export function releaseFocusFor(frame: HTMLIFrameElement) {
  const active = document.activeElement;
  if (!(active instanceof HTMLElement) || active === document.body || active === frame) return;
  // Not from under someone typing (a key on a button, as Escape, is not typing), and not while
  // the pointer is elsewhere.
  const typing = active.matches('input, textarea, [contenteditable="true"]') && performance.now() - typedAt < 2000;
  if (typing || !frame.matches(':hover')) return;
  active.blur();
  // WebKitGTK 2.52 (Ubuntu 24.04; not 2.50 or 2.54) can leave `activeElement` on the control; focusing this
  // window first makes the blur stick. Never for a window in the background, which it could raise.
  if (document.activeElement === active && document.hasFocus()) {
    window.focus();
    active.blur();
  }
  frame.addEventListener(
    'pointerleave',
    () => {
      if (document.activeElement === document.body) active.focus({ preventScroll: true });
    },
    { once: true }
  );
}

/** Call once in a page that hosts app frames. */
export function watchTyping() {
  window.addEventListener('keydown', () => (typedAt = performance.now()), true);
}
