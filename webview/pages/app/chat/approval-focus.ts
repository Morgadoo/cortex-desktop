/**
 * The keyboard's way into an approval card and out of it. The focus moves only when the person asks
 * (a key from an empty message box) or has just answered from the card, and never onto Allow.
 */

/** Shift+Tab with nothing typed: the person is going back into the page, not writing. */
export function goesToCard(e: { key: string; code: string; shiftKey: boolean; ctrlKey: boolean; altKey: boolean; metaKey: boolean }, typed: string): boolean {
  // GTK names Shift+Tab ISO_Left_Tab, so the code counts too.
  return e.shiftKey && (e.key === 'Tab' || e.code === 'Tab') && !e.ctrlKey && !e.altKey && !e.metaKey && typed === '';
}

/** Focuses the waiting card's first answer, which is Decline. False when no card waits. */
export function focusApprovalCard(): boolean {
  const first = document.querySelector<HTMLButtonElement>('.approval-card .dialog-actions button:not(:disabled)');
  first?.focus();
  return Boolean(first);
}

// Ahead of the message box's own keys, where Shift+Tab changes the mode: it sees the key as taken.
if (typeof document !== 'undefined') {
  document.addEventListener(
    'keydown',
    (e) => {
      const box = e.target;
      if (box instanceof HTMLTextAreaElement && box.classList.contains('composer-input') && goesToCard(e, box.value) && focusApprovalCard()) e.preventDefault();
    },
    true
  );
}

/** Redraws `host` and leaves the focus where it was on a card that is still there, and open what was open in it. */
export function keepingCardFocus(host: HTMLElement, redraw: () => void, cards = '.approval-card', key = 'data-request') {
  const at = document.activeElement;
  const card = at && host.contains(at) ? at.closest(cards) : null;
  const name = (el: Element) => el.getAttribute('aria-label') ?? el.textContent;
  // By its name, as another button can come before it.
  const alike = (of: Element) => [...of.querySelectorAll<HTMLElement>('button,summary')].filter((el) => name(el) === name(at!));
  const index = card ? alike(card).indexOf(at as HTMLElement) : -1;
  const open = [...host.querySelectorAll('.approval-card:has(details[open])')].map((c) => c.getAttribute('data-request'));
  redraw();
  for (const c of host.querySelectorAll('.approval-card')) if (open.includes(c.getAttribute('data-request'))) c.querySelector('details')!.open = true;
  const now = index < 0 ? undefined : [...host.querySelectorAll(cards)].find((c) => c.getAttribute(key) === card!.getAttribute(key));
  if (now) alike(now)[index]?.focus({ preventScroll: true });
}
