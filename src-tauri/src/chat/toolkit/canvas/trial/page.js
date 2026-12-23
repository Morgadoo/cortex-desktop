// In the page's own world, before its scripts. A page may capture the mouse after a click; here it
// is told that it did, and the pointer stays where it is. The `run` step is answered here, because
// only this world sees the page's variables.
(() => {
  const framed = __FRAMED__;
  if (framed === (window === top)) return;
  // As in the real frame, the news comes later and also when the same element asks again: a page
  // that asks from its own `pointerlockchange` goes round without end, and must not stop here.
  let holder = null;
  const changed = () => {
    // For the probe, which lives in another world and shares only the elements.
    (holder ?? document).dispatchEvent(new Event('cortex-mouse', { bubbles: true }));
    setTimeout(() => document.dispatchEvent(new Event('pointerlockchange')));
  };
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
