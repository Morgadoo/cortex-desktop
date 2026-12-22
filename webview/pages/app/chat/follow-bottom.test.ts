import assert from 'node:assert/strict';
import test from 'node:test';
import { FollowBottom } from './follow-bottom';

/** A scroller 500 px tall with the scrolling a browser does, and none of its layout. */
class Scroller extends EventTarget {
  scrollHeight = 1500;
  clientHeight = 500;
  firstElementChild = {};
  private top = 0;
  get scrollTop() {
    return this.top;
  }
  set scrollTop(top: number) {
    this.top = Math.max(0, Math.min(top, this.scrollHeight - this.clientHeight));
  }
  contains() {
    return false;
  }
  scrollTo({ top }: { top: number }) {
    this.to(top);
  }
  /** Moves to `top`, inside the page, and says so. */
  to(top: number) {
    this.scrollTop = top;
    this.dispatchEvent(new Event('scroll'));
  }
  wheel(deltaY: number) {
    this.dispatchEvent(Object.assign(new Event('wheel'), { deltaY }));
  }
  grow(px: number) {
    this.scrollHeight += px;
  }
}

function followed() {
  let changed: (entries: { target: unknown }[]) => void = () => {};
  class ResizeObserver {
    constructor(callback: typeof changed) {
      changed = callback;
    }
    observe() {}
  }
  Object.assign(globalThis, { document: { getSelection: () => null }, ResizeObserver });
  const scroller = new Scroller();
  const heard: number[] = [];
  const follow = new FollowBottom(scroller as unknown as HTMLElement, (px) => heard.push(px));
  follow.jump('auto');
  assert.equal(scroller.scrollTop, 1000);
  return { scroller, follow, heard, resized: (target: unknown = scroller.firstElementChild) => changed([{ target }]) };
}

test('the end is followed while the answer grows', () => {
  const { scroller, follow } = followed();
  scroller.grow(200);
  follow.keep();
  assert.equal(scroller.scrollTop, 1200);
});

test('a smooth scroll up that ends in steps of a pixel stays where the person left it', () => {
  const { scroller, follow } = followed();
  scroller.wheel(-60);
  // One notch of the wheel, as WebKitGTK glides it: fast, then slower and slower.
  for (const top of [985, 962, 948, 942, 941, 940.4, 940]) scroller.to(top);
  scroller.grow(200);
  follow.keep();
  assert.equal(scroller.scrollTop, 940);
});

test('coming back down near the end follows it again', () => {
  const { scroller, follow } = followed();
  scroller.wheel(-300);
  scroller.to(700);
  scroller.to(950);
  scroller.grow(200);
  follow.keep();
  assert.equal(scroller.scrollTop, 1200);
});

test('a page that got shorter at the end is still followed', () => {
  const { scroller, follow } = followed();
  scroller.grow(-300);
  scroller.to(scroller.scrollTop);
  scroller.grow(400);
  follow.keep();
  assert.equal(scroller.scrollTop, 1100);
});

test('a page that got shorter while its box did too is still followed', () => {
  const { scroller, follow } = followed();
  scroller.grow(-400);
  scroller.clientHeight = 460;
  scroller.to(600);
  scroller.grow(100);
  follow.keep();
  assert.equal(scroller.scrollTop, 740);
});

test('a card that loads after the redraw keeps the end in view', () => {
  const { scroller, follow, resized } = followed();
  follow.redrawn();
  scroller.grow(590);
  resized();
  assert.equal(scroller.scrollTop, 1590);
});

test('what the person opens stays under the pointer', () => {
  const { scroller, follow, resized } = followed();
  follow.redrawn();
  scroller.dispatchEvent(new Event('pointerdown'));
  scroller.grow(590);
  resized();
  assert.equal(scroller.scrollTop, 1000);
});

test('growth the view keeps up with is no distance from the end', () => {
  const { scroller, follow, heard } = followed();
  scroller.grow(200);
  follow.keep();
  scroller.grow(600);
  // The browser says the scroll of `keep` later, once the page grew again.
  scroller.dispatchEvent(new Event('scroll'));
  assert.deepEqual(heard, [0]);
});

test('the end stays in view when the box gets smaller, at any time, but only for a person at the end', () => {
  const { scroller, follow, resized } = followed();
  // Long after the last redraw.
  const later = performance.now() + 1e6;
  performance.now = () => later;
  scroller.clientHeight = 466;
  resized(scroller);
  assert.equal(scroller.scrollTop, 1034);
  scroller.grow(590);
  resized();
  assert.equal(scroller.scrollTop, 1034, 'what the person opened later does not move the page');
  scroller.to(400);
  scroller.clientHeight = 400;
  resized(scroller);
  assert.equal(scroller.scrollTop, 400);
  assert.equal(follow.atEnd, false);
});
