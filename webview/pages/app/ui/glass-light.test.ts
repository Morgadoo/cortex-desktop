/**
 * The pointer light of the glass material (ui/glass-light.ts) on a fake page: at most one frame
 * however many moves, rectangles read before any write, nothing written out of reach or while the
 * light is not allowed, and the rim going dark when the pointer leaves.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { type Box, INNER_FADE, INNER_REACH, type LightTarget, lightAllowed, MIN_GAP_MS, nearness, PointerLight, REACH } from './glass-light';

/** A surface that records the order of reads and writes in `log`. */
function surface(name: string, box: Box, log: string[]): LightTarget & { props: Map<string, string>; classes: Set<string> } {
  const props = new Map<string, string>();
  const classes = new Set<string>();
  return {
    props,
    classes,
    getBoundingClientRect() {
      log.push(`read ${name}`);
      return box;
    },
    style: {
      setProperty(prop: string, value: string) {
        log.push(`write ${name}`);
        props.set(prop, value);
      },
    },
    classList: { add: (c: string) => classes.add(c), remove: (c: string) => classes.delete(c) },
  };
}

/** A page whose frames run when `flush` is called, at the time given. */
function page(surfaces: LightTarget[], allowed = () => true) {
  const queue: ((now: number) => void)[] = [];
  let asked = 0;
  const light = new PointerLight({
    allowed,
    surfaces: () => surfaces,
    frame: (cb) => {
      asked++;
      queue.push(cb);
    },
  });
  const flush = (now: number) => {
    for (const cb of queue.splice(0)) cb(now);
  };
  return { light, flush, asked: () => asked };
}

const BOX: Box = { left: 100, top: 100, right: 300, bottom: 200 };

test('nearness: 1 on or inside the box, falling to 0 at the reach', () => {
  assert.equal(nearness(BOX, 150, 150), 1);
  assert.equal(nearness(BOX, 300, 200), 1);
  assert.equal(nearness(BOX, 100 - REACH / 2, 150), 0.5);
  assert.equal(nearness(BOX, 100, 100 - REACH), 0);
  assert.equal(nearness(BOX, 1000, 1000), 0);
});

test('nearness inside a large surface: lit near its edges, dark deep inside where the light cannot reach the rim', () => {
  const dialog: Box = { left: 0, top: 0, right: 1000, bottom: 800 };
  assert.equal(nearness(dialog, 30, 400), 1);
  assert.equal(nearness(dialog, INNER_REACH - INNER_FADE, 400), 1);
  assert.equal(nearness(dialog, INNER_REACH - INNER_FADE / 2, 400), 0.5);
  assert.equal(nearness(dialog, 500, 400), 0);
});

test('a pointer moving deep inside a large surface writes nothing to it', () => {
  const log: string[] = [];
  const dialog = surface('dialog', { left: 0, top: 0, right: 1000, bottom: 800 }, log);
  const p = page([dialog]);
  for (const [i, x] of [400, 450, 500, 550].entries()) {
    p.light.move(x, 400);
    p.flush(1000 + i * 100);
  }
  assert.equal(dialog.props.size, 0);
});

test('the light runs only with glass, full motion, a drawn blur, normal contrast and transparency', () => {
  assert.equal(lightAllowed({ material: 'glass', motion: 'full', blur: 'on', contrast: 'normal' }, false), true);
  assert.equal(lightAllowed({ material: 'solid', motion: 'full', blur: 'on' }, false), false);
  assert.equal(lightAllowed({ material: 'glass', motion: 'reduced', blur: 'on' }, false), false);
  assert.equal(lightAllowed({ material: 'glass', motion: 'off', blur: 'on' }, false), false);
  // The setting "Reduce transparency" (openspec glass-materials), as the system's request.
  assert.equal(lightAllowed({ material: 'glass', motion: 'full', blur: 'on', transparency: 'reduced' }, false), false);
  assert.equal(lightAllowed({ material: 'glass', motion: 'full', blur: 'off' }, false), false);
  assert.equal(lightAllowed({ material: 'glass', motion: 'full', blur: 'on', contrast: 'high' }, false), false);
  assert.equal(lightAllowed({ material: 'glass', motion: 'full', blur: 'on' }, true), false);
});

test('many moves before a frame ask for one frame, which reads every rectangle before writing', () => {
  const log: string[] = [];
  const a = surface('a', BOX, log);
  const b = surface('b', { left: 400, top: 100, right: 500, bottom: 200 }, log);
  const p = page([a, b]);
  for (let x = 100; x < 160; x += 5) p.light.move(x, 90);
  assert.equal(p.asked(), 1);
  p.flush(1000);
  const firstWrite = log.findIndex((l) => l.startsWith('write'));
  assert.ok(firstWrite > 0 && log.slice(firstWrite).every((l) => l.startsWith('write')), log.join(', '));
  assert.equal(a.props.get('--near'), nearness(BOX, 155, 90).toFixed(2));
  assert.equal(a.props.get('--mx'), '55px');
  assert.equal(a.props.get('--my'), '-10px');
  // b is out of reach and was never lit: nothing is written to it.
  assert.equal(b.props.size, 0);
});

test('nothing runs while the light is not allowed (reduced or no motion, solid, no blur)', () => {
  const log: string[] = [];
  const a = surface('a', BOX, log);
  const p = page([a], () => false);
  p.light.move(150, 150);
  p.light.over(a);
  assert.equal(p.asked(), 0);
  assert.equal(a.props.size, 0);
  assert.equal(a.classes.size, 0);
});

test('at most about 30 updates a second, and the rim goes dark when the pointer leaves', () => {
  const log: string[] = [];
  const a = surface('a', BOX, log);
  const p = page([a]);
  p.light.move(150, 150);
  p.flush(1000);
  assert.equal(a.props.get('--near'), '1.00');
  // Too soon after the last update: it waits for a later frame instead of writing.
  p.light.move(160, 150);
  log.length = 0;
  p.flush(1000 + MIN_GAP_MS / 2);
  assert.ok(!log.some((l) => l.startsWith('write')));
  p.flush(1000 + MIN_GAP_MS);
  assert.equal(a.props.get('--mx'), '60px');
  p.light.leave();
  p.flush(2000);
  assert.equal(a.props.get('--near'), '0.00');
  // Dark and far: later moves leave it alone.
  log.length = 0;
  p.light.move(900, 900);
  p.flush(3000);
  assert.ok(!log.some((l) => l.startsWith('write')), log.join(', '));
});

test('the hovered element is marked and lit from the pointer; the mark moves with the pointer', () => {
  const log: string[] = [];
  const row = surface('row', { left: 0, top: 40, right: 280, bottom: 72 }, log);
  const other = surface('other', { left: 0, top: 80, right: 280, bottom: 112 }, log);
  const p = page([]);
  p.light.over(row);
  p.light.move(30, 50);
  p.flush(1000);
  assert.ok(row.classes.has('hover-lit'));
  assert.equal(row.props.get('--hx'), '30px');
  assert.equal(row.props.get('--hy'), '10px');
  p.light.over(other);
  assert.ok(!row.classes.has('hover-lit') && other.classes.has('hover-lit'));
});
