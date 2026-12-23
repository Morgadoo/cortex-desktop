// In the page's own world, before its scripts. A page may capture the mouse after a click; here it
// is told that it did, and the pointer stays where it is. The `run` step is answered here, because
// only this world sees the page's variables.
(() => {
  const framed = __FRAMED__;
  if (framed === (window === top)) return;
  const tell = (report) => postMessage({ cortex: 'saw', report }, '*');

  // Storage, as the app's frame refuses it. A page that catches that would only look as if it kept
  // its data, so it is told apart from an error.
  for (const name of ['localStorage', 'sessionStorage']) {
    const real = Object.getOwnPropertyDescriptor(Window.prototype, name) ?? Object.getOwnPropertyDescriptor(window, name);
    Object.defineProperty(window, name, {
      configurable: true,
      get() {
        try {
          if (!framed) throw new DOMException('The operation is insecure.', 'SecurityError');
          return real.get.call(window);
        } catch (error) {
          tell({ refused: 'storage' });
          throw error;
        }
      },
    });
  }

  // As in the real frame, the news comes later and also when the same element asks again: a page
  // that asks from its own `pointerlockchange` goes round without end, and must not stop here.
  let holder = null;
  const changed = () => setTimeout(() => document.dispatchEvent(new Event('pointerlockchange')));
  Object.defineProperty(Document.prototype, 'pointerLockElement', { configurable: true, get: () => holder });
  Element.prototype.requestPointerLock = function () {
    holder = this;
    changed();
    return Promise.resolve();
  };
  Document.prototype.exitPointerLock = function () {
    if (!holder) return;
    holder = null;
    changed();
  };
  // Esc gives the mouse back before the page hears of the key, as the real frame does.
  addEventListener('keydown', (e) => e.key === 'Escape' && document.exitPointerLock(), true);
  const shown = (value) => {
    if (value === undefined) return 'undefined';
    if (typeof value === 'function') return 'a function';
    try {
      return JSON.stringify(value, (_, v) => (typeof v === 'number' && !Number.isInteger(v) ? Number(v.toFixed(3)) : v));
    } catch {
      return String(value);
    }
  };
  addEventListener('message', async (e) => {
    const m = e.data;
    if (e.source !== parent || m?.cortex !== 'run') return;
    e.stopImmediatePropagation();
    const answer = { cortex: 'ran', n: m.n };
    try {
      const AsyncFunction = (async () => {}).constructor;
      answer.value = String(shown(await new AsyncFunction(m.code)())).slice(0, 1200);
    } catch (error) {
      answer.failed = String(error?.message ?? error).slice(0, 300);
    }
    postMessage(answer, '*');
  });
})();
