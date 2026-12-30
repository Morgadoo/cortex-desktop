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
  /** The app that the person has used, when there is one. */
  app: { matches(): boolean; contains(): boolean } | null = null;
  querySelector() {
    return this.app;
  }
  getBoundingClientRect() {
    return { top: 60 };
  }
  /** Something in the page `at` px from its start, as the browser would place it. */
  card(at: number) {
    return { getBoundingClientRect: () => ({ top: 60 + at - this.top }) } as unknown as HTMLElement;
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

function followed(made: () => HTMLElement | null = () => null) {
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
  const follow = new FollowBottom(scroller as unknown as HTMLElement, (px) => heard.push(px), made);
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

test('an app the person is in stays where it is, and the end is followed again once they leave it', () => {
  const { scroller, follow } = followed();
  let inside = true;
  scroller.app = { matches: () => false, contains: () => inside };
  scroller.grow(480);
  follow.redrawn();
  assert.equal(scroller.scrollTop, 1000);
  inside = false;
  follow.redrawn();
  assert.equal(scroller.scrollTop, 1480);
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

/** A chat 1500 px long with a card in it, where the reply has just ended. */
function ended(at: number) {
  let card: HTMLElement | null = null;
  const all = followed(() => card);
  card = all.scroller.card(at);
  all.follow.rest();
  return { ...all, gone: () => (card = null) };
}

test('a reply that made something ends with its top in view, and the way to the end is offered', () => {
  const { scroller, follow, heard } = ended(700);
  assert.equal(scroller.scrollTop, 692);
  assert.equal(heard[heard.length - 1], 308);
  assert.ok(!follow.atEnd);
});

test('what was made and still fits above the end leaves the view at the end', () => {
  const { scroller, follow } = ended(1100);
  assert.equal(scroller.scrollTop, 1000);
  follow.keep();
  assert.equal(scroller.scrollTop, 1000);
});

test('an app that takes its height just after the redraw does not move the view off it', () => {
  const { scroller } = ended(700);
  scroller.to(1000);
  assert.equal(scroller.scrollTop, 692);
});

test('questions added under the reply do not take the view off what it made', () => {
  const { scroller, follow } = ended(700);
  scroller.grow(150);
  follow.redrawn();
  assert.equal(scroller.scrollTop, 692);
});

test('a person who scrolled away stays there when the reply ends', () => {
  const { scroller, follow } = followed(() => scroller.card(700));
  scroller.wheel(-60);
  scroller.to(400);
  follow.rest();
  assert.equal(scroller.scrollTop, 400);
});

test('the first move after the reply is the person’s: nothing brings the view back', () => {
  const { scroller, follow, resized } = ended(700);
  scroller.wheel(60);
  scroller.to(760);
  resized(scroller);
  follow.redrawn();
  assert.equal(scroller.scrollTop, 760, 'reading on, below the card');
  scroller.to(1000);
  scroller.grow(40);
  follow.redrawn();
  assert.equal(scroller.scrollTop, 1040, 'back at the end, it is followed');
});

test('the next reply is followed from its first words', () => {
  const { scroller, follow, heard, gone } = ended(700);
  gone();
  scroller.grow(200);
  follow.keep();
  assert.equal(scroller.scrollTop, 1200);
  assert.equal(heard[heard.length - 1], 0);
});

test('an app that comes back to its card when the panel closes is in view again', () => {
  const real = performance.now;
  let now = 1000;
  performance.now = () => now;
  try {
    // Open in the panel, the card is no place to rest: the end shows, and questions come under it.
    let card: HTMLElement | null = null;
    const { scroller, follow, resized } = followed(() => card);
    follow.rest();
    assert.ok(follow.atEnd);
    follow.jump('auto', true);
    now += 60_000;
    card = scroller.card(700);
    resized(scroller);
    scroller.to(1000);
    assert.equal(scroller.scrollTop, 692);
  } finally {
    performance.now = real;
  }
});
