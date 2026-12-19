/** Drive the real renderer loops with a manual clock and record their WebGL uniforms. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { setBackdrop, storedBackdrop } from './appearance';
import { createShaderBackdrop } from './backdropgl';
import { voiceOrb } from './orbgl';

function page(t: { after(callback: () => void): void }) {
  const frames = new Map<number, FrameRequestCallback>();
  const store = new Map<string, string>();
  const uniforms = new Map<string, number[]>();
  let serial = 0;
  let draws = 0;
  let contexts = 0;
  let focused = true;
  let available = true;
  const system = Object.assign(new EventTarget(), { matches: false });
  const dataset = { motion: 'full', theme: 'light' };
  const gl = new Proxy<Record<string, unknown>>(
    {
      getUniformLocation: (_: unknown, name: string) => name,
      uniform1f: (key: string, value: number) => uniforms.set(key, [value]),
      uniform3f: (key: string, ...rgb: number[]) => uniforms.set(key, rgb),
      drawArrays: () => draws++,
      getExtension: () => null,
    },
    { get: (target, key: string) => target[key] ?? (() => true) }
  );
  const canvas = Object.assign(new EventTarget(), {
    clientWidth: 800,
    clientHeight: 600,
    setAttribute() {},
    getContext() {
      contexts++;
      return available ? gl : null;
    },
  }) as unknown as HTMLCanvasElement;
  const doc = Object.assign(new EventTarget(), {
    documentElement: { dataset },
    hidden: false,
    hasFocus: () => focused,
    querySelector: () => null,
    createElement: () => canvas,
  });
  class Observer {
    observe() {}
    disconnect() {}
  }
  const globals = {
    document: doc,
    window: new EventTarget(),
    matchMedia: () => system,
    getComputedStyle: () => ({ getPropertyValue: () => '#4080ff' }),
    requestAnimationFrame(fn: FrameRequestCallback) {
      frames.set(++serial, fn);
      return serial;
    },
    cancelAnimationFrame: (id: number) => frames.delete(id),
    ResizeObserver: Observer,
    MutationObserver: Observer,
    localStorage: { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => store.set(k, v) },
  };
  for (const [key, value] of Object.entries(globals)) {
    const old = Object.getOwnPropertyDescriptor(globalThis, key);
    Object.defineProperty(globalThis, key, { configurable: true, value });
    t.after(() => {
      if (old) Object.defineProperty(globalThis, key, old);
      else Reflect.deleteProperty(globalThis, key);
    });
  }
  return {
    canvas,
    doc,
    store,
    frames,
    uniforms,
    system,
    dataset,
    contexts: () => contexts,
    disable: () => (available = false),
    focus(on: boolean) {
      focused = on;
      window.dispatchEvent(new Event(on ? 'focus' : 'blur'));
    },
    step(now: number) {
      for (const [id, fn] of [...frames]) {
        frames.delete(id);
        fn(now);
      }
      return draws;
    },
  };
}

test('Nebula requires a fresh opt-in and selecting a picture turns it off', (t) => {
  const p = page(t);
  assert.equal(storedBackdrop(), 'none');
  p.store.set('cortex.backdrop', 'nebula');
  assert.equal(storedBackdrop(), 'none');
  setBackdrop('nebula');
  assert.equal(storedBackdrop(), 'nebula');
  setBackdrop('custom');
  assert.equal(storedBackdrop(), 'custom');
  assert.equal(p.store.get('cortex.animatedBackground'), 'off');
});

test('Nebula caps even recolours at 30 fps, sleeps on blur or hide and releases listeners', (t) => {
  const p = page(t);
  const renderer = createShaderBackdrop(p.canvas)!;
  assert.equal(p.step(0), 1);
  renderer.recolor();
  assert.equal(p.step(33), 1);
  assert.equal(p.step(34), 2);
  p.focus(false);
  renderer.recolor();
  assert.equal(p.frames.size, 0);
  p.focus(true);
  assert.equal(p.step(100), 3);
  p.doc.hidden = true;
  p.doc.dispatchEvent(new Event('visibilitychange'));
  assert.equal(p.frames.size, 0);
  p.doc.hidden = false;
  p.doc.dispatchEvent(new Event('visibilitychange'));
  assert.equal(p.step(200), 4);
  p.system.matches = true;
  p.system.dispatchEvent(new Event('change'));
  p.step(250);
  assert.equal(p.frames.size, 0);
  renderer.destroy();
  p.focus(true);
  assert.equal(p.frames.size, 0);
});

test('voice keeps its CSS level, follows phases and accent in glass, and stops on reduced motion', (t) => {
  const p = page(t);
  let glass = false;
  let css = '';
  const button = {
    append() {},
    replaceChildren() {},
    classList: { add: () => (glass = true), remove: () => (glass = false) },
    style: { setProperty: (_: string, v: string) => (css = v) },
  } as unknown as HTMLElement;
  p.system.matches = true;
  const orb = voiceOrb(button);
  orb.setLevel(0.8);
  assert.equal(css, '0.80');
  assert.equal(p.contexts(), 0);
  p.system.matches = false;
  p.system.dispatchEvent(new Event('change'));
  assert.ok(glass);
  const start = performance.now() + 100;
  p.step(start);
  assert.deepEqual(p.uniforms.get('uLight'), [1]);
  assert.deepEqual(p.uniforms.get('uColor'), [32 / 255, 64 / 255, 0.5]);
  const value = (name: string) => p.uniforms.get(name)![0]!;
  assert.ok(value('uLevel') > 0);
  orb.setPhase('thinking');
  p.step(start + 100);
  const thinking = value('uSwirl');
  assert.ok(thinking > 1);
  orb.setPhase('acting');
  p.step(start + 200);
  assert.ok(value('uSwirl') > thinking);
  orb.setPhase('speaking');
  orb.setLevel(1);
  const before = value('uLevel');
  p.step(start + 300);
  assert.ok(value('uLevel') > before);
  p.system.matches = true;
  p.system.dispatchEvent(new Event('change'));
  assert.equal(glass, false);
  assert.equal(p.frames.size, 0);
  orb.destroy();
  p.disable();
  p.system.matches = false;
  const fallback = voiceOrb(button);
  fallback.setLevel(0.4);
  assert.equal(css, '0.40');
  assert.equal(glass, false);
  assert.equal(p.frames.size, 0);
  fallback.destroy();
});
