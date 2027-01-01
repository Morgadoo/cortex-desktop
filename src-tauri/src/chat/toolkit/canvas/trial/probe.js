// In a world of its own, in the app's frame: reports what goes wrong, makes the steps it is
// asked for, and says what the page shows.
(() => {
  const framed = __FRAMED__;
  const say = (report) => webkit.messageHandlers.cortex.postMessage(JSON.stringify(report));
  const short = (text, max = 300) => String(text ?? '').replace(/\s+/g, ' ').trim().slice(0, max);
  // Where the app's frame is in the page around it, as shares of the page: the picture shows the page.
  if (window === top && framed)
    addEventListener('DOMContentLoaded', () =>
      setTimeout(() => {
        const frame = document.querySelector('iframe');
        if (!frame) return;
        new ResizeObserver(() => {
          const at = frame.getBoundingClientRect();
          say({ frame: [at.left / innerWidth, at.top / innerHeight, at.width / innerWidth, at.height / innerHeight] });
        }).observe(frame);
      })
    );
  // A file the app gives goes to the page around it (downloads.js), which would ask where to save it.
  if (window === top)
    addEventListener('message', (e) => {
      // What the app saved (storage.js), for when it loads itself again.
      if (e.data?.method === 'cortex/storage' && e.data.params?.values) say({ kept: e.data.params.values });
      if (e.data?.method !== 'cortex/download') return;
      const { name, bytes } = e.data.params;
      say({ file: short(name, 80) || 'download', size: bytes.byteLength, begins: short(new TextDecoder().decode(bytes.slice(0, 600)), 160) });
    });
  if (framed === (window === top)) return;
  addEventListener('error', (e) => {
    const from = e.target !== window && (e.target?.src || e.target?.href);
    say(from ? { missing: short(from) } : { error: short(e.message), line: e.lineno });
  }, true);
  addEventListener('unhandledrejection', (e) => say({ error: short(e.reason?.message ?? e.reason) }));
  document.addEventListener('securitypolicyviolation', (e) => say({ blocked: short(e.blockedURI), kind: e.effectiveDirective }));

  const shown = (el) => el.getClientRects().length > 0 && getComputedStyle(el).visibility !== 'hidden';
  const CONTROLS = 'button, a[href], [role=button], input, select, textarea, summary';
  const FIELDS = 'input, select, textarea';
  // The fields a person fills letter by letter; a date, a colour or a slider is set whole.
  const WRITTEN = `textarea, ${['text', 'search', 'url', 'tel', 'password', 'email', 'number'].map((t) => `input[type=${t}]`).join(', ')}, input:not([type])`;
  const label = (el) => {
    const own = 'labels' in el && el.labels?.length ? [...el.labels[0].childNodes].filter((n) => !n.contains(el)).map((n) => n.textContent).join(' ') : '';
    return short(own, 60) || short(el.tagName === 'SELECT' ? el.selectedOptions[0]?.text : el.innerText || el.value || el.placeholder || el.getAttribute('aria-label') || el.title || el.id, 60);
  };
  const controls = () => [...document.querySelectorAll(CONTROLS)].filter(shown);
  const find = (name) => {
    const wanted = short(name).toLowerCase();
    const all = controls();
    return all.find((el) => label(el).toLowerCase() === wanted) ?? all.find((el) => label(el).toLowerCase().includes(wanted));
  };
  // The page may listen on the window, the document or the element in focus.
  const CODES = { ' ': 32, Enter: 13, Escape: 27, Tab: 9, Shift: 16, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40, Control: 17 };
  // The names of the keys themselves are taken too, in any case: `KeyW`, `Digit1`, `ShiftLeft`, `escape`.
  const NAMES = [...Object.keys(CODES), 'Alt', 'Meta', 'Backspace', 'Delete', 'Home', 'End', 'PageUp', 'PageDown'];
  const named = (name) => {
    const plain = String(name).replace(/^(?:key|digit)(?=.$)|(?<=^(?:shift|control|alt|meta))(?:left|right)$/gi, '');
    const long = plain.toLowerCase();
    return { space: ' ', esc: 'Escape', ctrl: 'Control', return: 'Enter' }[long] ?? NAMES.find((n) => n.toLowerCase() === long) ?? plain;
  };
  const key = (type, k) => {
    k = /^[A-Z]$/.test(k) ? k.toLowerCase() : k;
    const keyCode = CODES[k] ?? (k.length === 1 ? k.toUpperCase().charCodeAt(0) : 0);
    const side = /^(Shift|Control|Alt|Meta)$/.test(k) ? k + 'Left' : k;
    const code = /^[a-z]$/.test(k) ? 'Key' + k.toUpperCase() : /^\d$/.test(k) ? 'Digit' + k : k === ' ' ? 'Space' : side;
    const held = { shiftKey: k === 'Shift' && type === 'keydown', ctrlKey: k === 'Control' && type === 'keydown' };
    return (document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent(type, { key: k, code, keyCode, which: keyCode, ...held, bubbles: true, cancelable: true }));
  };
  const mouse = (type, el, x, y, button, moved = [0, 0]) => {
    const Kind = type.startsWith('pointer') ? PointerEvent : MouseEvent;
    const buttons = type.endsWith('down') ? (button === 2 ? 2 : 1) : 0;
    return el.dispatchEvent(new Kind(type, { clientX: x, clientY: y, movementX: moved[0], movementY: moved[1], button, buttons, bubbles: true, cancelable: true, view: window }));
  };
  const wait = (ms) => new Promise((done) => setTimeout(done, ms));
  // Long enough for the app to draw a few times: without the graphics card one picture can take
  // longer than a quick press or a short wait, and most apps read their keys and move as they draw.
  const hold = async (seconds, least) => {
    await wait(Math.min(__HELD__, Number(seconds) || least) * 1000);
    for (let i = 0; i < 3; i++) await Promise.race([new Promise(requestAnimationFrame), wait(500)]);
  };
  // The words that came onto the page while a step was made. A clock or a score that only counts is not news.
  const lines = () => (document.body?.innerText ?? '').split('\n').map((line) => short(line, 120)).filter(Boolean);
  const counted = (line) => line.replace(/\d+/g, '0');
  const came = (before) => {
    const had = new Set(before.map(counted));
    return short([...new Set(lines().filter((line) => !had.has(counted(line))))].join(' / '), 200);
  };

  // The element that captured the mouse (page.js): it gets every press and move, whatever is drawn over it.
  let captured = null;
  let again = 0;
  addEventListener(
    'cortex-mouse',
    (e) => {
      const to = e.target === document ? null : e.target;
      if (to && to === captured) again++;
      captured = to;
    },
    true
  );
  const under = (x, y) => captured ?? document.elementFromPoint(x, y) ?? document.body;
  // Where the pointer is: the middle until a step takes it elsewhere, and the middle for an app that
  // captured the mouse, which has no pointer.
  let pointer = null;
  const inside = (v, most) => Math.min(most - 1, Math.max(0, v));
  const place = (x, y) => [inside(x, innerWidth), inside(y, innerHeight)];
  const here = () => (captured || !pointer ? [innerWidth / 2, innerHeight / 2] : place(...pointer));
  // Says where step `n` lands before it is made, as shares of the frame, for the pointer that the
  // chat draws over the picture. The page itself gets no pointer.
  const lands = (n, at, to) => {
    const share = (point) => point && [point[0] / innerWidth, point[1] / innerHeight];
    say({ lands: n, at: share(at) ?? null, to: share(to) ?? null });
  };
  // The middle of an element, or null when that point is not on the visible part of the page.
  const spot = (el) => {
    const box = el.getBoundingClientRect();
    const [x, y] = [box.left + box.width / 2, box.top + box.height / 2];
    if (x < 0 || y < 0 || x >= innerWidth || y >= innerHeight) return null;
    if (el.contains(document.elementFromPoint(x, y))) return [x, y];
    // Scrolled out of a part of the page that scrolls by itself.
    for (let at = el.parentElement; at && at !== document.body; at = at.parentElement) {
      if (getComputedStyle(at).overflow === 'visible') continue;
      const part = at.getBoundingClientRect();
      if (x < part.left || x > part.right || y < part.top || y > part.bottom) return null;
    }
    return [x, y];
  };
  const called = (el) => { const own = el.closest(CONTROLS); return own ? `"${label(own)}"` : `<${el.tagName.toLowerCase()}>`; };
  // The piece of text under the pointer: WebKit gives no click when it is replaced during the press,
  // even where its element stays. Beside its lines the click is given.
  const textAt = (el, x, y) => {
    const text = document.caretRangeFromPoint(x, y)?.startContainer;
    if (text?.nodeType !== Node.TEXT_NODE || !el.contains(text)) return null;
    const lines = document.createRange();
    lines.selectNodeContents(text);
    return [...lines.getClientRects()].some((r) => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom) ? text : null;
  };
  // Down, a while and up, as a hand does. The click goes to what holds both places, and to nothing
  // when the app took away what was pressed. An app that answers to the press itself may do that.
  const tap = async (at, n, { press, seconds, away } = {}) => {
    const el = away ?? under(...at);
    const text = away ? null : textAt(el, ...at);
    const took = ['pointerdown', 'mousedown'].map((type) => mouse(type, el, ...at, n)).at(-1);
    const field = el.closest(FIELDS);
    if (took && field) field.focus();
    else if (took && !captured && document.activeElement?.matches(FIELDS)) document.activeElement.blur();
    // Read before the pause, in which the app may draw.
    await null;
    const rewritten = text && !text.isConnected;
    await wait(0);
    const answered = !el.isConnected;
    await (press ? hold(seconds, 0.15) : wait(100));
    const up = away?.isConnected ? away : under(...at);
    for (const type of ['pointerup', 'mouseup']) mouse(type, up, ...at, n);
    if (n !== 0 || answered) return;
    if (el.isConnected && text && !rewritten && !text.isConnected)
      throw new Error(`the click was lost, as it is for the user: the app writes the text of ${called(el)} again while it is pressed`);
    let both = el.isConnected ? el : null;
    while (both && !both.contains(up)) both = both.parentElement;
    if (both) mouse('click', both, ...at, n);
    else throw new Error(`the click was lost, as it is for the user: the app replaced ${called(el)} while the mouse was down on it`);
  };
  // In the place of what the field has, to whatever has the focus after each letter: a pause lets
  // the app draw. The end of a long text goes without one, to stay within the time of a step.
  const write = async (el, letters) => {
    el.select();
    const until = performance.now() + 1200;
    for (const [n, letter] of letters.entries()) {
      if (!document.activeElement?.matches(WRITTEN))
        throw new Error(`the field lost the focus after "${letters.slice(0, n).join('')}": the app drew it again, so the user has to click it for each letter`);
      const k = letter === '\n' ? 'Enter' : letter;
      if (key('keydown', k)) document.execCommand('insertText', false, letter);
      key('keyup', k);
      if (performance.now() < until) await wait(20);
    }
    document.activeElement?.dispatchEvent(new Event('change', { bubbles: true }));
  };
  const STEPS = {
    async click(name, _, __, n) {
      if (captured) throw new Error(`the app has the mouse captured, so the user has no pointer to click "${short(name, 60)}" with; an app gives the mouse back with document.exitPointerLock() when it shows something to click, and the user with Esc`);
      const el = find(name);
      if (!el) throw new Error(`nothing on the page is called "${short(name, 60)}"`);
      const seen = spot(el);
      lands(n, seen);
      if (!seen) {
        const box = el.getBoundingClientRect();
        return tap([box.left + box.width / 2, box.top + box.height / 2], 0, { away: el });
      }
      const over = under(...seen);
      const same = el.contains(over) || over.contains(el) || [...(el.labels ?? [])].some((l) => l.contains(over));
      if (!same) throw new Error(`${called(over)} is drawn over "${short(name, 60)}", so the user cannot click it`);
      pointer = seen;
      for (const type of ['pointermove', 'mousemove']) mouse(type, over, ...seen, 0);
      await tap(seen, 0, { away: over !== el && over.contains(el) ? el : null });
    },
    async key(name, step, before) {
      const k = named(name);
      key('keydown', k);
      await hold(step.seconds, 0.1);
      const during = came(before);
      key('keyup', k);
      return during;
    },
    // Several keys down at the same time, as in running and jumping.
    async keys(names, step, before) {
      const all = (Array.isArray(names) ? names : [names]).slice(0, 5).map(named);
      if (!all.length) throw new Error('`keys` names no key');
      for (const k of all) key('keydown', k);
      await hold(step.seconds, 0.1);
      const during = came(before);
      for (const k of all.reverse()) key('keyup', k);
      return during;
    },
    wait: (seconds) => hold(seconds, 0),
    async type(text, step) {
      const el = step.into ? find(step.into) : document.activeElement;
      if (!el || !('value' in el)) throw new Error('there is no field to write in');
      if (el.disabled || el.readOnly) throw new Error('the field takes no text now');
      el.focus();
      if (text !== '' && el.matches(WRITTEN)) return write(el, [...String(text)]);
      const option = el.tagName === 'SELECT' && [...el.options].find((o) => short(o.text).toLowerCase() === short(text).toLowerCase());
      if (option) text = option.value;
      const proto = Object.getPrototypeOf(el);
      Object.getOwnPropertyDescriptor(proto, 'value')?.set?.call(el, text);
      for (const type of ['input', 'change']) el.dispatchEvent(new Event(type, { bubbles: true }));
    },
    // Where the pointer is, or at the point the step gives.
    async press(button, step, before, at) {
      if (!/^(left|right)$/i.test(button)) return STEPS.key(button, step, before);
      if (Array.isArray(step?.at) && !captured) {
        const [toX, toY] = step.at.map(Number);
        if (!(toX >= 0 && toY >= 0 && toX < innerWidth && toY < innerHeight)) throw new Error(`the point is outside the app, which is ${innerWidth} x ${innerHeight} here`);
        pointer = [toX, toY];
        const over = under(toX, toY);
        for (const type of ['pointermove', 'mousemove']) mouse(type, over, toX, toY, 0);
      }
      lands(at, here());
      await tap(here(), /right/i.test(button) ? 2 : 0, { press: true, seconds: step?.seconds });
    },
    // Points across and down, a little at a time, as a hand does.
    async move(by, _, __, n) {
      const [dx, dy] = [Number(by?.[0]) || 0, Number(by?.[1]) || 0];
      const [x, y] = here();
      const to = captured ? [x + dx, y + dy] : place(x + dx, y + dy);
      lands(n, [x, y], to);
      for (let i = 1; i <= 10; i++) {
        const [atX, atY] = [x + ((to[0] - x) * i) / 10, y + ((to[1] - y) * i) / 10];
        const el = under(atX, atY);
        for (const type of ['pointermove', 'mousemove']) mouse(type, el, atX, atY, 0, [dx / 10, dy / 10]);
        await wait(16);
      }
      if (!captured) pointer = to;
    },
  };

  // Text that can hardly be told from what is behind it. Only plain colours are compared: over a
  // picture or a gradient nothing is said.
  const colour = (text) => {
    const n = text.match(/[\d.]+/g)?.map(Number) ?? [];
    return { rgb: n.slice(0, 3), alpha: n[3] ?? 1 };
  };
  const light = (rgb) => {
    const [r, g, b] = rgb.map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const behind = (el) => {
    for (let at = el; at; at = at.parentElement) {
      const style = getComputedStyle(at);
      if (style.backgroundImage !== 'none') return null;
      const { rgb, alpha } = colour(style.backgroundColor);
      if (alpha > 0.95) return rgb;
      if (alpha > 0.05) return null;
    }
    return null;
  };
  // The system draws a select, light and whatever background the page asks for.
  const SYSTEM = [246, 246, 246];
  const systems = (el) => el.tagName === 'SELECT' && getComputedStyle(el).appearance !== 'none' && !getComputedStyle(el).colorScheme.includes('dark');
  const faint = () =>
    controls()
      .filter((el) => short(el.innerText) && !el.disabled)
      .filter((el) => {
        const back = systems(el) ? SYSTEM : behind(el);
        const front = colour(getComputedStyle(el).color);
        if (!back || front.alpha < 0.95 || front.rgb.length < 3) return false;
        const [a, b] = [light(front.rgb), light(back)].sort((m, n) => n - m);
        return (a + 0.05) / (b + 0.05) < 1.8;
      })
      .map((el) => label(el) + (systems(el) ? " (a select keeps the system's light background unless it has appearance: none)" : ''))
      .slice(0, 12);
  // What reaches past the right edge of the frame, the outermost of each, where the page has to be
  // moved sideways to see it.
  const sideways = () => {
    if (document.documentElement.scrollWidth <= innerWidth + 1) return [];
    const past = [...(document.body?.querySelectorAll('*') ?? [])].filter((el) => {
      const at = el.getBoundingClientRect();
      return at.width > 2 && at.height > 2 && at.right > innerWidth + 1 && getComputedStyle(el).position !== 'fixed';
    });
    const outer = past.filter((el) => !past.includes(el.parentElement));
    return outer.slice(0, 3).map((el) => {
      const name = el.id ? `#${el.id}` : el.classList[0] ? `.${el.classList[0]}` : '';
      return `<${el.tagName.toLowerCase()}>${short(name, 40)} (${Math.round(el.getBoundingClientRect().right)} px)`;
    });
  };
  // The words at the end of the last step: what comes between two steps counts for the second.
  let last = null;
  addEventListener('message', async (e) => {
    const m = e.data;
    // The answer to a `run` step, from the page's own world (page.js).
    if (e.source === window && m?.cortex === 'ran') {
      say({ step: m.n, value: m.value, failed: m.failed });
      last = null;
    }
    if (e.source !== parent || !m) return;
    if (m.cortex === 'step') {
      const kind = Object.keys(STEPS).find((k) => k in m.step);
      try {
        if (!kind) throw new Error('unknown step');
        const before = last ?? lines();
        const during = await STEPS[kind](m.step[kind], m.step, before, m.n);
        await wait(100);
        say({ step: m.n, done: true, came: during || came(before) });
        last = lines();
      } catch (error) {
        say({ step: m.n, failed: short(error.message) });
      }
    }
    if (m.cortex === 'faint') say({ faint: faint() });
    // Not when the frame did not take that width: nothing would be known.
    if (m.cortex === 'fit' && Math.abs(innerWidth - m.width) <= 1) say({ fit: innerWidth, over: Math.max(0, document.documentElement.scrollWidth - innerWidth), past: sideways() });
    if (m.cortex === 'read')
      say({ faint: faint(), title: document.title, text: short(document.body?.innerText, 1500), controls: controls().map(label).slice(0, 40), held: captured !== null, again, wide: document.documentElement.scrollWidth > innerWidth + 1 });
  });
})();
