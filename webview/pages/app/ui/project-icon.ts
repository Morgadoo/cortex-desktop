/** Project icons share the existing emoji field; only known glyphs and colours become styles. */
import { ACCENTS, BACKGROUNDS } from '../theme/appearance';
import { translate } from '../core/i18n';
import { h } from './h';
import { icon, isIconName } from './icons';
import { REGULAR } from './icon-glyphs';
import { popover } from './overlay';

const colours = [...ACCENTS, ...BACKGROUNDS.filter((p) => p.label === 'Ocean' || p.label === 'Ember').map((p) => ({ id: p.id, label: p.label, ...p.accent }))];

export function projectMark(value = '') {
  const [prefix, name, colour] = value.split(':');
  const custom = prefix === 'glyph';
  return {
    name: custom && name && isIconName(name) ? name : 'folder',
    colour: custom ? colours.find((c) => c.id === colour) : undefined,
    emoji: custom ? '' : value,
  };
}

function tint(colour?: (typeof colours)[number]) {
  return colour ? { '--mark-light': colour.light, '--mark-dark': colour.dark } : {};
}

export function projectIcon(value: string, size: number) {
  const { name, colour, emoji } = projectMark(value);
  return h('span', { class: 'project-mark', style: tint(colour), 'aria-hidden': 'true' }, emoji || icon(name, size));
}

function label(name: string) {
  const words = name.replace(/([A-Z])/g, ' $1');
  const key = words.charAt(0).toUpperCase() + words.slice(1).toLowerCase();
  return translate(key) ?? key;
}

export function matchingIcons(query: string) {
  const term = query.trim().toLocaleLowerCase();
  return Object.keys(REGULAR)
    .filter(isIconName)
    .filter((name) => !term || name.toLowerCase().includes(term) || label(name).toLocaleLowerCase().includes(term));
}

export function iconPicker(initial: string, save: (value: string) => void) {
  const anchor = h('button', { class: 'project-title-icon', title: 'Icon' }, projectIcon(initial, 22));
  anchor.addEventListener('click', () => {
    let { name, colour } = projectMark(initial);
    const search = h('input', { class: 'input', type: 'search', placeholder: 'Search icons', 'aria-label': 'Search icons' });
    const grid = h('div', { class: 'project-glyphs' });
    const swatches = h('div', { class: 'project-colours' });
    const preview = h('span');
    const value = () => ['glyph', name, colour?.id ?? ''].join(':');
    const select = () => {
      preview.replaceChildren(projectIcon(value(), 22));
      for (const b of grid.querySelectorAll('button')) b.setAttribute('aria-pressed', String(b.value === name));
      for (const b of swatches.querySelectorAll('button')) b.setAttribute('aria-pressed', String(b.value === colour?.id));
    };
    const draw = () => {
      grid.replaceChildren(
        ...matchingIcons(search.value).map((key) =>
          h(
            'button',
            {
              class: 'icon-btn',
              title: label(key),
              value: key,
              on: {
                click: () => {
                  name = key;
                  select();
                },
              },
            },
            icon(key, 18)
          )
        )
      );
      select();
    };
    for (const c of colours) {
      swatches.append(
        h('button', {
          class: 'project-mark',
          title: c.label,
          'aria-label': c.label,
          value: c.id,
          style: tint(c),
          on: {
            click: () => {
              colour = c;
              select();
            },
          },
        })
      );
    }
    search.addEventListener('input', draw);
    draw();
    const apply = (next: string) => {
      close();
      initial = next;
      anchor.replaceChildren(projectIcon(next, 22));
      save(next);
    };
    const panel = h(
      'div',
      { class: 'menu project-picker' },
      search,
      grid,
      swatches,
      h('button', { class: 'menu-item', on: { click: () => apply('') } }, icon('reset', 16), 'Reset icon and colour'),
      h('div', { class: 'dialog-actions' }, preview, h('button', { class: 'btn btn-primary', on: { click: () => apply(value()) } }, 'Save'))
    );
    const close = popover(anchor, panel);
    search.focus();
  });
  return anchor;
}
