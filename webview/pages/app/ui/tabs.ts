import { h } from './h';

let nextId = 0;

/** How many a tab holds. An empty one has no number: a row of zeros only takes the room of the names. */
export function tabCount(n: number | undefined): HTMLElement | null {
  return n ? h('span', { class: 'tab-count' }, String(n)) : null;
}

/** Rebuild a strip without stealing focus from search or another control on a data refresh. */
export function replaceStrip(previous: HTMLElement, next: HTMLElement): HTMLElement {
  const focused = previous.contains(document.activeElement);
  previous.replaceWith(next);
  if (focused) next.querySelector<HTMLElement>('[tabindex="0"]')?.focus();
  return next;
}

export function tabStrip<T extends string>(style: 'tabs' | 'segmented', options: { value: T; label: string; count?: number }[], value: T, onChange: (value: T) => void, group?: { label: string; panel?: HTMLElement }): HTMLElement {
  const panel = group?.panel;
  const radio = style === 'segmented' && !panel;
  const root = h('div', { class: style, role: radio ? 'radiogroup' : 'tablist', 'aria-label': group?.label });
  // The consumer replaces the contents of a single panel on each selection.
  if (panel) {
    panel.id ||= 'ui-panel-' + ++nextId;
    panel.setAttribute('role', 'tabpanel');
    panel.tabIndex = 0;
  }
  const buttons = options.map((option, index) => {
    const button = h(
      'button',
      {
        type: 'button',
        class: style === 'tabs' ? 'tab' : 'seg',
        role: radio ? 'radio' : 'tab',
        id: panel ? panel.id + '-tab-' + index : undefined,
        'aria-controls': panel?.id,
      },
      option.label,
      tabCount(option.count)
    );
    button.addEventListener('click', () => activate(index));
    button.addEventListener('keydown', (event) => {
      if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
      const { key } = event;
      let next: number;
      if (key === 'Home') next = 0;
      else if (key === 'End') next = options.length - 1;
      else if (key === 'ArrowLeft' || key === 'ArrowRight') {
        const rtl = getComputedStyle(root).direction === 'rtl';
        next = index + ((key === 'ArrowLeft') === rtl ? 1 : -1);
      } else if (radio && (key === 'ArrowUp' || key === 'ArrowDown')) next = index + (key === 'ArrowUp' ? -1 : 1);
      else return;
      event.preventDefault();
      activate((next + options.length) % options.length);
    });
    return button;
  });

  function select(index: number) {
    buttons.forEach((button, i) => {
      const selected = index === i;
      button.tabIndex = selected ? 0 : -1;
      button.classList.toggle('active', selected);
      button.setAttribute(radio ? 'aria-checked' : 'aria-selected', String(selected));
      if (selected && panel) panel.setAttribute('aria-labelledby', `${panel.id}-tab-${i}`);
    });
  }

  function activate(index: number) {
    const option = options[index];
    if (!option) return;
    select(index);
    buttons[index]?.focus();
    onChange(option.value);
  }

  root.append(...buttons);
  select(
    Math.max(
      0,
      options.findIndex((o) => o.value === value)
    )
  );
  return root;
}
