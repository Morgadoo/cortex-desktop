/** One owner per composer. Cancelling also invalidates any IPC reply already in flight. */
export function actionPreview(lookup: (text: string, current: () => boolean) => Promise<void>, hide: () => void) {
  let pending: ReturnType<typeof setTimeout> | undefined;
  let generation = 0;
  const dismiss = () => {
    ++generation;
    clearTimeout(pending);
    pending = undefined;
    hide();
  };
  const schedule = (text: string, enabled: boolean) => {
    dismiss();
    if (!enabled || text.length > 4096 || text.trimStart().startsWith('/') || text.trim().split(/\s+/u, 3).length < 3) return;
    const id = generation;
    const current = () => generation === id;
    pending = setTimeout(() => {
      void lookup(text, current)
        .catch(() => {
          // Missing IPC or centroids leave ordinary chat untouched. Never report a draft.
          if (current()) hide();
        })
        .finally(() => {
          if (current()) pending = undefined;
        });
    }, 250);
  };
  return { dismiss, schedule, pending: () => pending !== undefined };
}
