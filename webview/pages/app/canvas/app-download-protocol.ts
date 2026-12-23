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
