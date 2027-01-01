/**
 * A very small stand-in for the DOM, enough for a test to call a renderer that builds elements
 * with `h()`, `icon()` and `createElementNS` and then read what it built: tags, classes,
 * attributes, text and children. No layout, no styles, no selectors; Node has no window.
 */

export class FakeNode {
  parentNode: FakeElement | null = null;
  childNodes: FakeNode[] = [];
  nodeType = 1;
  get isConnected(): boolean {
    return false;
  }
  get textContent(): string {
    return this.childNodes.map((c) => c.textContent).join('');
  }
  set textContent(text: string) {
    this.replaceChildren(new FakeText(text));
  }
  append(...nodes: (FakeNode | string)[]) {
    for (const n of nodes) {
      const node = typeof n === 'string' ? new FakeText(n) : n;
      node.parentNode?.childNodes.splice(node.parentNode.childNodes.indexOf(node), 1);
      node.parentNode = this as unknown as FakeElement;
      this.childNodes.push(node);
    }
  }
  replaceChildren(...nodes: (FakeNode | string)[]) {
    for (const c of this.childNodes) c.parentNode = null;
    this.childNodes = [];
    this.append(...nodes);
  }
  get parentElement(): FakeElement | null {
    return this.parentNode;
  }
}

export class FakeText extends FakeNode {
  override nodeType = 3;
  get length(): number {
    return this.data.length;
  }
  appendData(data: string) {
    this.data += data;
  }
  constructor(public data: string) {
    super();
  }
  override get textContent(): string {
    return this.data;
  }
  override set textContent(text: string) {
    this.data = text;
  }
}

export class FakeElement extends FakeNode {
  readonly attributes = new Map<string, string>();
  readonly dataset: Record<string, string> = {};
  readonly listeners = new Map<string, ((event?: unknown) => void)[]>();
  readonly style = {
    props: new Map<string, string>(),
    setProperty(k: string, v: string) {
      this.props.set(k, v);
    },
  };
  constructor(readonly tagName: string) {
    super();
  }
  get className(): string {
    return this.attributes.get('class') ?? '';
  }
  set className(v: string) {
    this.attributes.set('class', v);
  }
  get classList() {
    const list = () => this.className.split(/\s+/).filter(Boolean);
    const set = (names: string[]) => (this.className = names.join(' '));
    return {
      contains: (c: string) => list().includes(c),
      add: (...cs: string[]) => set([...new Set([...list(), ...cs])]),
      remove: (...cs: string[]) => set(list().filter((x) => !cs.includes(x))),
      toggle: (c: string, on?: boolean) => {
        const want = on ?? !list().includes(c);
        set(want ? [...new Set([...list(), c])] : list().filter((x) => x !== c));
        return want;
      },
    };
  }
  setAttribute(k: string, v: string) {
    if (k === 'class') this.className = v;
    else this.attributes.set(k, String(v));
  }
  removeAttribute(k: string) {
    this.attributes.delete(k);
  }
  getAttribute(k: string): string | null {
    return k === 'class' ? this.className : (this.attributes.get(k) ?? null);
  }
  addEventListener(type: string, fn: (event?: unknown) => void) {
    this.listeners.set(type, [...(this.listeners.get(type) ?? []), fn]);
  }
  /** Runs the element's `type` listeners, as a click would. */
  fire(type: string, event?: unknown) {
    for (const fn of this.listeners.get(type) ?? []) fn(event);
  }
  remove() {
    this.parentNode?.childNodes.splice(this.parentNode.childNodes.indexOf(this), 1);
    this.parentNode = null;
  }
}

/** Installs the stand-in as `document` and returns what reads the built tree. */
export function installFakeDom() {
  const doc = {
    documentElement: new FakeElement('html'),
    createElement: (tag: string) => new FakeElement(tag),
    createElementNS: (_ns: string, tag: string) => new FakeElement(tag),
    createTextNode: (text: string) => new FakeText(text),
  };
  (globalThis as unknown as { document: unknown }).document = doc;
  // No layout, so nothing changes its size.
  const Sizes = class {
    observe() {}
    disconnect() {}
  };
  (globalThis as { ResizeObserver?: unknown }).ResizeObserver ??= Sizes;
}

/** Every element under `root` (itself included), depth first. */
export function all(root: unknown): FakeElement[] {
  const out: FakeElement[] = [];
  const walk = (n: FakeNode) => {
    if (n instanceof FakeElement) out.push(n);
    for (const c of n.childNodes) walk(c);
  };
  for (const r of Array.isArray(root) ? root : [root]) walk(r as FakeNode);
  return out;
}

/** The elements under `root` with class `name`. */
export function byClass(root: unknown, name: string): FakeElement[] {
  return all(root).filter((e) => e.classList.contains(name));
}

/** The elements under `root` with tag `tag`. */
export function byTag(root: unknown, tag: string): FakeElement[] {
  return all(root).filter((e) => e.tagName === tag);
}
