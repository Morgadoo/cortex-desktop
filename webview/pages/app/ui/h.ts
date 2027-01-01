/** The element builder: `h()` makes elements from tags, attributes and children, never from HTML. */
import { iconOnlyLabel } from './a11y';
import { icon } from './icons';

type Child = Node | string | null | undefined | false;
type Attrs = Record<string, unknown> & {
  class?: string;
  on?: Partial<{ [K in keyof HTMLElementEventMap]: (event: HTMLElementEventMap[K]) => void }>;
};

/** `h('button', { class: 'x', on: { click } }, 'Label')`. Strings become text, never HTML. */
export function h<K extends keyof HTMLElementTagNameMap>(tag: K, attrs: Attrs = {}, ...children: (Child | Child[])[]): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (value === undefined || value === null || value === false) continue;
    if (key === 'on') {
      for (const [event, handler] of Object.entries(value as Record<string, EventListener>)) {
        el.addEventListener(event, handler);
      }
    } else if (key === 'class') {
      el.className = String(value);
    } else if (key === 'style' && typeof value === 'object') {
      // Through CSSOM: the page's CSP forbids inline style attributes.
      for (const [prop, v] of Object.entries(value as Record<string, string>)) el.style.setProperty(prop, v);
    } else if (key === 'dataset') {
      Object.assign(el.dataset, value);
    } else if (key in el && typeof value !== 'string') {
      (el as unknown as Record<string, unknown>)[key] = value;
    } else {
      el.setAttribute(key, value === true ? '' : String(value));
    }
  }
  // A button showing only an icon is named by its tooltip, for screen readers and voice control.
  const label = iconOnlyLabel(tag, attrs, children);
  if (label) el.setAttribute('aria-label', label);
  if (tag === 'summary' || (tag === 'button' && attrs['aria-expanded'] !== undefined && !attrs['aria-haspopup'])) {
    const marker = icon('chevron', 14);
    marker.classList.add('disclosure-marker');
    el.append(marker);
  }
  append(el, children);
  return el;
}

function append(el: Element, children: (Child | Child[])[]) {
  for (const child of children.flat()) {
    if (child === null || child === undefined || child === false) continue;
    el.append(typeof child === 'string' ? document.createTextNode(child) : child);
  }
}

/** Draws `el` again with `children` in place: one that was there never leaves the page, or a field in it would lose the keyboard. */
export function arrange(el: Element, children: (Element | null)[]) {
  const next = children.filter((c) => c !== null);
  for (const old of [...el.children]) if (!next.includes(old)) old.remove();
  next.forEach((c, i) => el.children[i] !== c && el.insertBefore(c, el.children[i] ?? null));
}

export function clear(el: Element, ...children: (Child | Child[])[]) {
  el.replaceChildren();
  append(el, children);
}
