/** A row of controls that stay the same elements when it is drawn again: one replaced between a press and its release loses the click, the focus and its open menu. */
import { h } from './h';
import { KeyedRows } from './keyed-rows';

/** The control that was pressed. A handler takes it from the event: the one it was made with may never have been on the page. */
export const pressed = (e: Event) => e.currentTarget as HTMLElement;

type Controls = Record<string, HTMLElement | null>;

/**
 * Each drawing makes its controls anew, with what a click does in `onclick`, and gives them here
 * by name. One that was there stays, takes only what differs from the last drawing (its
 * translation and the marks of its open menu stay too), and does what the new one does.
 * Another listener stays the first drawing's: only for one that holds nothing of it.
 */
export class KeptRow {
  private readonly rows = new KeyedRows();
  private drawn = new Map<string, { el: HTMLElement; was: HTMLElement }>();

  constructor(readonly el: HTMLElement) {}

  update(controls: Controls) {
    const next: typeof this.drawn = new Map();
    for (const [key, now] of Object.entries(controls)) {
      if (!now) continue;
      const was = now.cloneNode(true) as HTMLElement;
      const old = this.drawn.get(key);
      if (old) alter(old.el, old.was, now);
      const el = old?.el ?? now;
      el.onclick = now.onclick;
      next.set(key, { el, was });
    }
    this.drawn = next;
    this.rows.update(this.el, [...next], ([key, { el }]) => ({ key, fields: [el], render: () => el }));
  }
}

/** A bar of rows, by the class of each. `lost` says where the keyboard goes on when the control with the focus is gone. */
export class KeptBar {
  private readonly rows: KeptRow[];

  constructor(
    readonly el: HTMLElement,
    rows: string[],
    private readonly lost?: () => void
  ) {
    this.rows = rows.map((name) => new KeptRow(h('div', { class: name })));
    el.append(...this.rows.map((row) => row.el));
  }

  update(...controls: Controls[]) {
    const focused = this.el.contains(document.activeElement);
    controls.forEach((row, i) => this.rows[i]!.update(row));
    if (focused && !this.el.contains(document.activeElement)) this.lost?.();
  }
}

function alter(el: Node, was: Node, now: Node) {
  // The text that is pressed stays too: WebKit loses the click of a text that is replaced.
  if (now.nodeValue !== was.nodeValue) el.nodeValue = now.nodeValue;
  if (now.nodeType === 3) return;
  const [shown, before, after] = [el, was, now] as HTMLElement[] as [HTMLElement, HTMLElement, HTMLElement];
  for (const name of new Set([...before.getAttributeNames(), ...after.getAttributeNames()])) {
    const value = after.getAttribute(name);
    if (value === before.getAttribute(name)) continue;
    // Through CSSOM: the page's CSP forbids inline style attributes.
    if (name === 'style') shown.style.cssText = value ?? '';
    else if (value === null) shown.removeAttribute(name);
    else shown.setAttribute(name, value);
  }
  const kinds = (node: Node) => [...node.childNodes].map((child) => child.nodeName).join();
  if (kinds(el) === kinds(now) && kinds(was) === kinds(now)) [...now.childNodes].forEach((child, i) => alter(el.childNodes[i]!, was.childNodes[i]!, child));
  else shown.replaceChildren(...now.childNodes);
}
