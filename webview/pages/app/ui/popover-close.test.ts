/** A menu closes when the focus leaves it or a dialog opens, and not while the focus is still to go there. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { all, FakeElement, installFakeDom } from '../../../testing/fake-dom';
import { modal, popover } from './overlay';

installFakeDom();
const body = new FakeElement('body');
const nothing = () => {};
Object.assign(document, { body, querySelectorAll: () => [], addEventListener: nothing, removeEventListener: nothing });
Object.assign(globalThis, {
  window: { innerWidth: 900, innerHeight: 600 },
  HTMLElement: FakeElement,
  MutationObserver: class {
    observe = nothing;
    disconnect = nothing;
  },
});
Object.assign(FakeElement.prototype, {
  matches: () => false,
  querySelector: () => null,
  querySelectorAll: () => [],
  getBoundingClientRect: () => ({ top: 0, bottom: 0, left: 0 }),
  contains(this: FakeElement, other: FakeElement) {
    return all(this).includes(other);
  },
  hasAttribute(this: FakeElement, name: string) {
    return this.attributes.has(name);
  },
});

const element = (tag: string) => new FakeElement(tag) as FakeElement & HTMLElement;
const open = () => body.childNodes.some((el) => el instanceof FakeElement && el.classList.contains('popover'));

/** An open menu with one entry; `to` moves the focus from that entry to another element, or to none. */
function menu() {
  const [anchor, entry] = [element('button'), element('button')];
  popover(anchor, entry);
  const pop = entry.parentNode!;
  const to = (relatedTarget: unknown) => {
    for (const fn of pop.listeners.get('focusout') ?? []) (fn as (e: unknown) => void)({ relatedTarget });
  };
  return { anchor, entry, to };
}

test('a menu closes when the focus goes from it to another part of the page', () => {
  const { anchor, entry, to } = menu();
  for (const stays of [entry, anchor, null]) {
    to(stays);
    assert.ok(open(), 'on another entry, on its control, or with the window in the background');
  }
  to(element('button'));
  assert.ok(!open());
});

test('a dialog that opens closes the menu, wherever the focus is', () => {
  menu();
  void modal(() => element('p'));
  assert.ok(!open());
});
