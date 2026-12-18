/**
 * "Undo" after a deletion (UX audit U1-05): the toast stays about 8 seconds. A chat goes to
 * Recently deleted at once and Undo restores it; a project has no bin, so its deletion waits out
 * the toast and Undo cancels it before anything is removed. No window code here, so it is tested.
 */

/** How long the Undo toast stays, in milliseconds. */
export const UNDO_MS = 8000;

/** A deletion waiting out its Undo window. */
export interface Pending {
  /** Cancels it; false when it already ran. */
  undo(): boolean;
  /** Resolves true once it ran, false when it was undone. */
  readonly done: Promise<boolean>;
}

/** The timer calls, so a test can drive the clock. */
export interface Timer {
  set(run: () => void, ms: number): unknown;
  clear(handle: unknown): void;
}

const realTimer: Timer = {
  set: (run, ms) => setTimeout(run, ms),
  clear: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>),
};

/** Runs `commit` after `ms` unless undone first. */
export function afterUndoWindow(commit: () => unknown, ms: number = UNDO_MS, timer: Timer = realTimer): Pending {
  let state: 'waiting' | 'ran' | 'undone' = 'waiting';
  let settle: (ran: boolean) => void = () => undefined;
  const done = new Promise<boolean>((resolve) => (settle = resolve));
  const handle = timer.set(() => {
    if (state !== 'waiting') return;
    state = 'ran';
    void Promise.resolve()
      .then(commit)
      .finally(() => settle(true));
  }, ms);
  return {
    undo() {
      if (state !== 'waiting') return false;
      state = 'undone';
      timer.clear(handle);
      settle(false);
      return true;
    },
    done,
  };
}
