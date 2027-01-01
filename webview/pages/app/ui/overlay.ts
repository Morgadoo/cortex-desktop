/** What floats over the page: modal dialogs, prompts, confirmations, popovers and toasts. */
import { menuRoles } from './a11y';
import { h } from './h';
import { menuKey } from './menu-keys';
import { leave } from './motion';

/** What Tab can reach inside a dialog, as shown. */
function focusables(box: HTMLElement): HTMLElement[] {
  return [...box.querySelectorAll<HTMLElement>('summary, button:not([disabled]), [href], input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])')].filter(
    (el) => el.getClientRects().length > 0
  );
}

let dialogIds = 0;
/** The open popover's close, so the next one to open closes it properly. */
let closeOpenPopover: (() => void) | null = null;

/**
 * A modal dialog over the page. Resolves when closed. It is named by its first heading, keeps
 * Tab inside itself, and gives the focus back to where it was when it closes.
 */
export function modal(build: (close: () => void) => HTMLElement, wide = false, canDismiss = () => true): Promise<void> {
  return new Promise((resolve) => {
    // A menu that is open would stay on top of the dialog.
    closeOpenPopover?.();
    const before = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const backdrop = h('div', { class: 'modal-backdrop' });
    let closed = false;
    const close = () => {
      if (closed) return;
      closed = true;
      // It fades out (ui/motion.ts); meanwhile it is `.leaving` and takes no keys or clicks.
      leave(backdrop);
      document.removeEventListener('keydown', onKey);
      if (before?.isConnected) before.focus();
      resolve();
    };
    const box = h('div', { class: wide ? 'modal modal-wide' : 'modal', role: 'dialog', 'aria-modal': 'true' });
    const onKey = (e: KeyboardEvent) => {
      // A modal opened on top of this one (a connection's set-up over the agent wizard) takes
      // the keys: Escape closes only the topmost.
      const backdrops = document.querySelectorAll('.modal-backdrop:not(.leaving)');
      if (backdrops[backdrops.length - 1] !== backdrop) return;
      if (e.key === 'Escape') {
        // Taken: Esc closes this dialog and does nothing else (not stop a reply, `chat/esc-order.ts`).
        e.preventDefault();
        if (canDismiss()) close();
      } else if (e.key === 'Tab') trapTab(box, e);
    };
    box.append(build(close));
    const heading = box.querySelector<HTMLElement>('h1, h2, h3');
    if (heading) {
      heading.id ||= ['dialog-title', ++dialogIds].join('-');
      box.setAttribute('aria-labelledby', heading.id);
    }
    backdrop.append(box);
    backdrop.addEventListener('mousedown', (e) => {
      if (e.target === backdrop && canDismiss()) close();
    });
    document.addEventListener('keydown', onKey);
    document.body.append(backdrop);
    (box.querySelector<HTMLElement>('input, textarea, [autofocus]') ?? focusables(box)[0])?.focus();
  });
}

/** Tab from the last control goes to the first, Shift+Tab from the first to the last. */
function trapTab(box: HTMLElement, e: KeyboardEvent) {
  const controls = focusables(box);
  if (!controls.length) return;
  const first = controls[0]!;
  const last = controls[controls.length - 1]!;
  const inside = box.contains(document.activeElement);
  if (e.shiftKey && (document.activeElement === first || !inside)) {
    e.preventDefault();
    last.focus();
  } else if (!e.shiftKey && (document.activeElement === last || !inside)) {
    e.preventDefault();
    first.focus();
  }
}

/** A one-field prompt in a modal; resolves to the trimmed value or null. `action` names what its button does ("Create", "Rename"). */
export function promptText(title: string, value = '', placeholder = '', action = 'Save'): Promise<string | null> {
  let result: string | null = null;
  return modal((close) => {
    const input = h('input', { class: 'input', value, placeholder });
    const submit = () => {
      result = input.value.trim() || null;
      close();
    };
    input.addEventListener('keydown', (e) => {
      if (e.key !== 'Enter') return;
      // Else the same key press reaches the button that opened the prompt, focused again on
      // closing, and opens it once more.
      e.preventDefault();
      submit();
    });
    return h(
      'div',
      { class: 'dialog-small' },
      h('h2', {}, title),
      input,
      h('div', { class: 'dialog-actions' }, h('button', { class: 'btn btn-secondary', on: { click: close } }, 'Cancel'), h('button', { class: 'btn btn-primary', on: { click: submit } }, action))
    );
  }).then(() => result);
}

/**
 * Asks before an action; `body` may be several sentences, each its own paragraph (and
 * translation). `cancel` names the button that says no ("Don't allow" for a permission).
 */
export function confirmDialog(title: string, body: string | (string | (Node | string)[])[], action = 'Delete', danger = true, cancel = 'Cancel'): Promise<boolean> {
  let ok = false;
  return modal((close) =>
    h(
      'div',
      { class: 'dialog-small' },
      h('h2', {}, title),
      (Array.isArray(body) ? body : [body]).map((text) => h('p', { class: 'muted' }, text)),
      h(
        'div',
        { class: 'dialog-actions' },
        h('button', { class: 'btn btn-secondary', on: { click: close } }, cancel),
        h(
          'button',
          {
            class: danger ? 'btn btn-danger' : 'btn btn-primary',
            on: {
              click: () => {
                ok = true;
                close();
              },
            },
          },
          action
        )
      )
    )
  ).then(() => ok);
}

/** What can take the focus in a menu: its entries and switches, when shown. */
function entriesOf(scope: Element): HTMLElement[] {
  return [...scope.querySelectorAll<HTMLElement>('button:not([disabled]), input:not([disabled]):not([type="hidden"])')].filter((el) => el.getClientRects().length > 0 && !el.closest('.flyout:not(.open)'));
}

/**
 * Escape and the arrow keys in an open popover (`menu-keys.ts` says what each key does). The
 * entries are those of the open flyout when the focus is in it (the + menu's submenus), else
 * those of the popover outside its flyouts.
 */
function menuKeys(pop: HTMLElement, anchor: HTMLElement, close: () => void) {
  return (e: KeyboardEvent) => {
    const target = e.target as HTMLElement | null;
    // The slash menu hangs from the composer's text: the composer owns those keys.
    if (target === anchor && anchor.matches('textarea, input')) return;
    const inside = Boolean(target && pop.contains(target));
    if (e.key !== 'Escape' && !inside) return;
    const flyout = target?.closest<HTMLElement>('.flyout') ?? null;
    const scope = flyout ?? pop;
    const entries = entriesOf(scope).filter((el) => flyout || !el.closest('.flyout'));
    const action = menuKey(e.key, {
      index: target ? entries.indexOf(target) : -1,
      count: entries.length,
      inSub: Boolean(flyout),
      onSub: Boolean(target?.classList.contains('has-sub')),
      inText: Boolean(target?.matches('input:not([type="checkbox"]), textarea')),
    });
    if (!action) return;
    e.preventDefault();
    e.stopPropagation();
    if (action.kind === 'close') {
      close();
      // Back where the menu was opened from, so the keyboard carries on there.
      if (inside) anchor.focus();
    } else if (action.kind === 'move') entries[action.index]?.focus();
    else if (action.kind === 'openSub') target?.click();
    else {
      flyout?.classList.remove('open');
      pop.querySelector<HTMLElement>('.has-sub.active')?.focus();
    }
  };
}

/**
 * A floating menu anchored under `anchor`; closes on outside click and on Escape. With
 * `focus`, the focus goes to its first entry, for menus that are moved through by keyboard.
 */
/** Where a menu goes: on the side asked for when it fits there, otherwise on the side with more room. */
export function popoverSide(rect: { top: number; bottom: number }, height: number, window: number, wanted: 'below' | 'above'): 'below' | 'above' {
  const room = { above: rect.top - 14, below: window - rect.bottom - 14 };
  if (height <= room[wanted]) return wanted;
  return room.above > room.below ? 'above' : 'below';
}

/** Puts an open menu next to `at`; called again when its contents change size. */
export function placePopover(pop: HTMLElement, at: Element, wanted: 'below' | 'above') {
  const rect = at.getBoundingClientRect();
  const height = pop.offsetHeight;
  const side = popoverSide(rect, height, window.innerHeight, wanted);
  const top = side === 'above' ? rect.top - height - 6 : Math.min(rect.bottom + 6, window.innerHeight - height - 8);
  pop.style.top = `${Math.max(8, top)}px`;
  // It grows from the control that opened it, above or below.
  if (side === 'above') pop.dataset.side = 'above';
  else delete pop.dataset.side;
}

/** `beside` is the box the menu must not cover, when it is more than the control that opened it. */
export function popover(anchor: HTMLElement, content: HTMLElement, placement: 'below' | 'above' = 'below', options: { focus?: boolean; beside?: Element | null } = {}): () => void {
  // One popover at a time: the open one closes properly (its listeners, its trigger's state).
  closeOpenPopover?.();
  document.querySelectorAll('.popover').forEach((p) => p.remove());
  const pop = h('div', { class: 'popover' }, content);
  document.body.append(pop);
  let closed = false;
  const at = options.beside ?? anchor;
  const left = Math.min(Math.max(8, at.getBoundingClientRect().left), window.innerWidth - pop.offsetWidth - 8);
  pop.style.left = `${left}px`;
  placePopover(pop, at, placement);
  // A menu says it is one, and its entries what they are; submenus filled in later too.
  menuRoles(pop);
  const roles = new MutationObserver(() => menuRoles(pop));
  roles.observe(pop, { childList: true, subtree: true });
  const isMenu = Boolean(pop.querySelector('.menu'));
  if (isMenu) {
    if (!anchor.hasAttribute('aria-haspopup')) anchor.setAttribute('aria-haspopup', 'menu');
    anchor.setAttribute('aria-expanded', 'true');
  }
  // The control's tooltip would sit on top of what it has just opened.
  const tip = anchor.getAttribute('title');
  if (tip !== null) anchor.removeAttribute('title');
  const close = () => {
    if (closeOpenPopover === close) closeOpenPopover = null;
    if (closed) return;
    closed = true;
    leave(pop);
    roles.disconnect();
    if (isMenu) anchor.setAttribute('aria-expanded', 'false');
    if (tip !== null && !anchor.hasAttribute('title')) anchor.setAttribute('title', tip);
    document.removeEventListener('mousedown', outside, true);
    document.removeEventListener('keydown', onKey, true);
  };
  const outside = (e: MouseEvent) => {
    if (!pop.contains(e.target as Node) && !anchor.contains(e.target as Node)) close();
  };
  // Left with Tab, it closes. The focus on its control is not in it yet: Tab still goes there.
  pop.addEventListener('focusout', (e) => {
    const to = e.relatedTarget as Node | null;
    if (to && !pop.contains(to) && !anchor.contains(to)) close();
  });
  const keys = menuKeys(pop, anchor, close);
  // A popover removed by the next one opening never had its close called: it lets keys pass.
  const onKey = (e: KeyboardEvent) => (pop.isConnected ? keys(e) : document.removeEventListener('keydown', onKey, true));
  // Capture: an Escape for the menu must not also close what is behind it (a side panel).
  document.addEventListener('keydown', onKey, true);
  closeOpenPopover = close;
  setTimeout(() => document.addEventListener('mousedown', outside, true));
  if (options.focus)
    entriesOf(pop)
      .find((el) => !el.closest('.flyout'))
      ?.focus();
  return close;
}

let toastTimer: number | undefined;

/** Puts a toast on the page: at the bottom, or above a message box that reaches down there. */
function showToast(el: HTMLElement): void {
  document.body.append(el);
  const tops = [...document.querySelectorAll('.composer-box')]
    .map((box) => box.getBoundingClientRect())
    .filter((box) => box.height > 0 && box.bottom > window.innerHeight - 24 - el.offsetHeight)
    .map((box) => box.top);
  if (tops.length) el.style.bottom = `${window.innerHeight - Math.min(...tops) + 8}px`;
}
export function toast(message: string, kind: 'info' | 'error' = 'info') {
  document.querySelector('.toast')?.remove();
  const el = h('div', { class: `toast toast-${kind}`, role: 'status' }, message);
  showToast(el);
  clearTimeout(toastTimer);
  // A long message stays long enough to be read.
  const shortest = kind === 'error' ? 6000 : 3000;
  toastTimer = window.setTimeout(() => leave(el), Math.max(shortest, Math.min(8000, message.length * 55)));
}

/**
 * A toast with an Undo button (UX audit U1-05), for `ms` (about 8 s, `core/undo.ts`). Undo runs
 * `undo` once and closes the toast; another toast replaces it.
 */
export function undoToast(message: string, undo: () => void, ms: number): void {
  actionToast(message, 'Undo', undo, ms);
}

/** A toast with one button, `label`, that runs `act` once and closes the toast, for `ms`. */
export function actionToast(message: string, label: string, act: () => void, ms: number, extra?: { label: string; act: () => void }): void {
  document.querySelector('.toast')?.remove();
  const action = h('button', { class: 'toast-action', type: 'button' }, label);
  const el = h('div', { class: 'toast toast-info toast-with-action', role: 'status' }, h('span', {}, message), extra ? h('button', { class: 'toast-action', type: 'button', on: { click: extra.act } }, extra.label) : null, action);
  action.addEventListener('click', () => {
    leave(el);
    act();
  });
  showToast(el);
  clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => leave(el), ms);
}
