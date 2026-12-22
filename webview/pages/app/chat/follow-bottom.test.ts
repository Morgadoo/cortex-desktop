import assert from 'node:assert/strict';
import test from 'node:test';
import { FollowBottom } from './follow-bottom';

/** A scroller 500 px tall with the scrolling a browser does, and none of its layout. */
class Scroller extends EventTarget {
  scrollHeight = 1500;
  clientHeight = 500;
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
  Object.assign(globalThis, { document: { getSelection: () => null } });
  const scroller = new Scroller();
  const follow = new FollowBottom(scroller as unknown as HTMLElement, () => {});
  follow.jump('auto');
  assert.equal(scroller.scrollTop, 1000);
  return { scroller, follow };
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
