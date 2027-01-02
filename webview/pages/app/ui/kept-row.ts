/** A row of controls that stay the same elements when it is drawn again: one replaced between a press and its release loses the click, the focus and its open menu. */
import { h } from './h';
import { KeyedRows } from './keyed-rows';

/** The control that was pressed. A handler takes it from the event: the one it was made with may never have been on the page. */
export const pressed = (e: Event) => e.currentTarget as HTMLElement;

/** A row of a long list, made only when one of its `fields` is not what it was. */
type Row = { key?: string; fields: readonly unknown[]; make: () => HTMLElement };
type Controls = Record<string, HTMLElement | Row | null>;

/**
 * Each drawing makes its controls anew, with what a click does in `onclick`, and gives them here
 * by name. One that was there stays, takes only what differs from the last drawing (its
 * translation and the marks of its open menu stay too), and does what the new one does.
 * That goes for what is in it too. Another listener stays the first drawing's: only for one
 * that holds nothing of it.
 */
export class KeptRow {
  private readonly rows = new KeyedRows();
  private drawn = new Map<string, { el: HTMLElement; was: HTMLElement; fields?: readonly unknown[] }>();

  constructor(readonly el: HTMLElement) {}

  update(controls: Controls) {
    const next: typeof this.drawn = new Map();
    for (const [key, given] of Object.entries(controls)) {
      if (!given) continue;
      const old = this.drawn.get(key);
      const row = 'make' in given ? given : null;
      if (row && old?.fields && row.fields.every((value, i) => value === old.fields![i])) {
        next.set(key, old);
        continue;
      }
      const now = row ? row.make() : (given as HTMLElement);
      const was = now.cloneNode(true) as HTMLElement;
      if (old) alter(old.el, old.was, now);
      next.set(key, { el: old?.el ?? now, was, fields: row?.fields });
    }
    this.drawn = next;
    this.rows.update(this.el, [...next], ([key, { el }]) => ({ key, fields: [el], render: () => el }));
  }
}

/** What a list shows, in order, each by a name: its `data-row`, for one that acts on a thing of its own, or what it is. */
export class Rows {
  readonly controls: Controls = {};

  append(...rows: (HTMLElement | Row)[]) {
    for (const row of rows) {
      // Never a whole number alone: an object would put it before the others.
      let key = ['row', 'make' in row ? row.key : (row.dataset.row ?? row.className.split(' ')[0])].join();
      while (key in this.controls) key += '+';
      this.controls[key] = row;
    }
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
  shown.onclick = after.onclick;
  const [there, then] = [[...el.childNodes], [...was.childNodes]];
  // Something else changed what is in it: that is not the last drawing any more.
  if (there.map(kind).join() !== then.map(kind).join()) return shown.replaceChildren(...now.childNodes);
  // A mark that comes or goes leaves what is beside it where it is.
  let at = 0;
  for (const child of [...now.childNodes]) {
    const same = then.findIndex((node, i) => i >= at && kind(node) === kind(child));
    while (at < same) (there[at++] as ChildNode).remove();
    if (same < 0) el.insertBefore(child, there[at] ?? null);
    else alter(there[at]!, then[at++]!, child);
  }
  while (at < there.length) (there[at++] as ChildNode).remove();
}

/** What a part is: its tag, and its name or the first of its classes, as the others say how it is now. */
function kind(node: Node) {
  const named = (name: string) => (node.nodeType === 1 ? (node as Element).getAttribute(name) : null);
  return [node.nodeName, named('data-nav') ?? named('data-row') ?? named('class')?.split(' ')[0]].join();
}
