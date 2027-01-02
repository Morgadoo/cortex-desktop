/** A notice covers nothing: the page, the dialogs and the menus end above it, and Tab reaches it from a dialog. */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';
import { all, FakeElement, installFakeDom } from '../../../testing/fake-dom';
import { actionToast, modal, popover } from './overlay';

installFakeDom();
const body = new FakeElement('body');
const nothing = () => {};
const keys: ((e: unknown) => void)[] = [];
const resized: (() => void)[] = [];
const shown = (name: string) => all(body).filter((el) => el.classList.contains(name) && !el.classList.contains('leaving'));
Object.assign(document, {
  body,
  activeElement: null,
  querySelector: (selector: string) => (selector.startsWith('.toast') ? (shown('toast')[0] ?? null) : null),
  querySelectorAll: (selector: string) => (selector.startsWith('.modal-backdrop') ? shown('modal-backdrop') : []),
  addEventListener: (type: string, fn: (e: unknown) => void) => void (type === 'keydown' && keys.push(fn)),
  removeEventListener: nothing,
});
Object.assign(globalThis, {
  window: { innerWidth: 900, innerHeight: 600, setTimeout: () => 0 },
  HTMLElement: FakeElement,
  MutationObserver: class {
    observe = nothing;
    disconnect = nothing;
  },
  ResizeObserver: class {
    constructor(changed: () => void) {
      resized.push(changed);
    }
    observe = nothing;
  },
});
Object.assign(FakeElement.prototype, {
  matches: () => false,
  querySelector: () => null,
  querySelectorAll(this: FakeElement, selector: string) {
    return selector.startsWith('summary') ? all(this).filter((el) => ['button', 'summary'].includes(el.tagName)) : [];
  },
  getClientRects: () => [1],
  getBoundingClientRect: () => ({ top: 400, bottom: 430, left: 0 }),
  contains(this: FakeElement, other: FakeElement) {
    return all(this).includes(other);
  },
  hasAttribute: () => false,
  closest(this: FakeElement, selector: string) {
    const folded = (el: FakeElement) => el.parentNode?.tagName === 'details' && !el.parentNode.attributes.has('open') && el.tagName !== 'summary';
    for (let el: FakeElement | null = this; el; el = el.parentNode) if (selector.startsWith('details') ? folded(el) || (selector.includes('[inert]') && el.attributes.has('inert')) : el.classList.contains(selector.slice(1))) return el;
    return null;
  },
  focus(this: FakeElement) {
    (document as unknown as { activeElement: unknown }).activeElement = this;
  },
});
Object.defineProperty(FakeElement.prototype, 'isConnected', { get: () => true });
Object.defineProperty(FakeElement.prototype, 'offsetHeight', {
  get(this: FakeElement) {
    return this.classList.contains('toast') ? 40 : 120;
  },
});

const button = (name: string) => {
  const el = new FakeElement('button');
  el.textContent = name;
  return el as FakeElement & HTMLElement;
};
const room = () => (document.documentElement as unknown as FakeElement).style.props.get('--notice');
const focused = () => (document.activeElement as unknown as FakeElement).textContent;
/** As GTK sends it: Shift+Tab has no name there, only its code. */
const tab = (shiftKey = false, key = shiftKey ? 'Unidentified' : 'Tab') => {
  let taken = false;
  for (const fn of keys) fn({ key, code: 'Tab', shiftKey, preventDefault: () => (taken = true) });
  return taken;
};

test('a notice has a strip of its own, for as long as it is there, and an open menu moves out of it', () => {
  popover(button('opener'), button('entry'));
  const menu = shown('popover')[0]!;
  const top = () => Number.parseFloat((menu.style as unknown as { top: string }).top);
  assert.equal(top(), 436, 'under the control that opened it');
  const before = document.activeElement;
  actionToast('Some tools are off.', 'Review', nothing, 1000);
  assert.equal(room(), '64px');
  assert.ok(top() + 120 <= 600 - 64, `the menu ends at ${top() + 120}`);
  assert.equal(document.activeElement, before, 'the focus stays where it was');
  assert.equal(shown('toast')[0]!.getAttribute('role'), 'status');
  shown('toast')[0]!.remove();
  for (const changed of resized) changed();
  assert.equal(room(), '0px');
  assert.equal(top(), 436);
  menu.remove();
});

test('Tab goes from a dialog to the notice and back, and round the dialog where there is none', () => {
  const [first, middle, last] = [button('first'), button('middle'), button('last')];
  void modal(() => {
    const box = new FakeElement('div');
    box.append(first, middle, last);
    return box as unknown as HTMLElement;
  });
  last.focus();
  assert.ok(tab());
  assert.equal(focused(), 'first');
  actionToast('Some tools are off.', 'Review', nothing, 1000);
  assert.equal(focused(), 'first');
  for (const [from, back, to] of [
    [last, false, 'Review'],
    [null, false, 'first'],
    [first, true, 'Review'],
    [null, true, 'last'],
  ] as const) {
    from?.focus();
    assert.ok(tab(back));
    assert.equal(focused(), to);
  }
  middle.focus();
  assert.ok(!tab(), "between two controls the page's own order holds");
});

/** A window on top of the others, with what is given in it. */
const over = (...parts: FakeElement[]) => {
  shown('toast')[0]?.remove();
  void modal(() => {
    const box = new FakeElement('div');
    box.append(...parts);
    return box as unknown as HTMLElement;
  });
};

test('what a folded section hides is no control of the window, until it is open', () => {
  const [first, hidden] = [button('first'), button('hidden')];
  const [section, line, inner] = ['details', 'summary', 'div'].map((tag) => new FakeElement(tag)) as [FakeElement, FakeElement, FakeElement];
  line.textContent = 'Advanced';
  inner.append(hidden);
  section.append(line, inner);
  over(first, section);
  (line as FakeElement & HTMLElement).focus();
  assert.ok(tab());
  assert.equal(focused(), 'first');
  assert.ok(tab(true));
  assert.equal(focused(), 'Advanced');
  section.setAttribute('open', '');
  assert.ok(!tab(), 'the page goes on to what is shown now');
  first.focus();
  assert.ok(tab(true));
  assert.equal(focused(), 'hidden');
  inner.setAttribute('inert', '');
  first.focus();
  assert.ok(tab(true));
  assert.equal(focused(), 'Advanced', 'nor is what waits for an answer');
});

test('a window over a window keeps the keyboard, by either name of Shift+Tab', () => {
  const [first, last] = [button('upper first'), button('upper last')];
  over(first, last);
  for (const key of ['Unidentified', 'Tab']) {
    first.focus();
    assert.ok(tab(true, key));
    assert.equal(focused(), 'upper last');
  }
  assert.ok(tab());
  assert.equal(focused(), 'upper first');
});

test('in a menu over a window Tab goes through the menu, and from its ends to the window', () => {
  over(button('window first'), button('window last'));
  const menu = new FakeElement('div');
  const entries = [button('one'), button('two')] as const;
  menu.append(...entries);
  popover(button('opener'), menu as unknown as HTMLElement);
  entries[0].focus();
  assert.ok(!tab());
  entries[1].focus();
  assert.ok(!tab(true));
  assert.ok(tab());
  assert.equal(focused(), 'window first');
  entries[0].focus();
  assert.ok(tab(true));
  assert.equal(focused(), 'window last');
});

test('nothing in the window is as high as the window itself, so that it ends above a notice', () => {
  const styles = join('webview', 'styles', 'app');
  const files = (readdirSync(styles, { recursive: true } as never) as unknown as string[]).filter((file) => file.endsWith('.css'));
  assert.ok(files.length > 50);
  for (const file of files) assert.ok(!/100d?vh/.test(readFileSync(join(styles, file), 'utf8')), `${file}: use --page-height`);
});
