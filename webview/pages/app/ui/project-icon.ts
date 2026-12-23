/** Project icons share the existing emoji field; only known glyphs and colours become styles. */
import { ACCENTS, BACKGROUNDS } from '../theme/appearance';
import { translate } from '../core/i18n';
import { h } from './h';
import { icon, isIconName, type IconName } from './icons';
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

/** Literal labels let the catalogue check every glyph, including new ones. */
const keyLabel = 'Key icon';
const labels: Record<IconName, string> = {
  apps: 'Apps',
  archive: 'Archive',
  arrowDown: 'Arrow down',
  back: 'Back',
  bell: 'Bell',
  bolt: 'Bolt',
  book: 'Book',
  bookmark: 'Bookmark',
  brain: 'Brain',
  branch: 'Branch',
  calendar: 'Calendar',
  chart: 'Chart',
  chat: 'Chat',
  chatDashed: 'Chat dashed',
  check: 'Check',
  checkCircle: 'Check circle',
  checklist: 'Checklist',
  chevron: 'Chevron',
  chevronLeft: 'Chevron left',
  chevronRight: 'Chevron right',
  chevronUp: 'Chevron up',
  clock: 'Clock',
  close: 'Close',
  code: 'Code',
  columnAdd: 'Column add',
  columnDelete: 'Column delete',
  columns: 'Columns',
  context: 'Context',
  copy: 'Copy',
  discord: 'Discord',
  dot: 'Dot',
  download: 'Download',
  edit: 'Edit',
  expand: 'Expand',
  eye: 'Eye',
  file: 'File',
  files: 'Files',
  folder: 'Folder',
  forward: 'Forward',
  globe: 'Globe',
  grid: 'Grid',
  hand: 'Hand',
  image: 'Image',
  info: 'Info',
  key: keyLabel,
  library: 'Library',
  link: 'Link',
  list: 'List',
  listOrdered: 'List ordered',
  menu: 'Menu',
  mic: 'Mic',
  monitor: 'Monitor',
  moon: 'Moon',
  more: 'More',
  outputs: 'Outputs',
  palette: 'Palette',
  pause: 'Pause',
  pencil: 'Pencil',
  pin: 'Pin',
  play: 'Play',
  plug: 'Plug',
  plus: 'Plus',
  quote: 'Quote',
  react: 'React',
  redo: 'Redo',
  reset: 'Reset',
  retry: 'Retry',
  rowAdd: 'Row add',
  rowDelete: 'Row delete',
  rule: 'Rule',
  search: 'Search',
  send: 'Send',
  settings: 'Settings',
  share: 'Share',
  shield: 'Shield',
  sidebar: 'Sidebar',
  skill: 'Skill',
  slack: 'Slack',
  sparkle: 'Sparkle',
  speaker: 'Speaker',
  spinner: 'Spinner',
  star: 'Star',
  stop: 'Stop',
  sun: 'Sun icon',
  table: 'Table',
  tag: 'Tag',
  telegram: 'Telegram',
  terminal: 'Terminal',
  thumbDown: 'Thumb down',
  thumbUp: 'Thumb up',
  timer: 'Timer',
  tool: 'Tool',
  trash: 'Trash',
  trend: 'Trend',
  undo: 'Undo',
  upload: 'Upload',
  user: 'User',
  video: 'Video',
  wait: 'Wait',
  wave: 'Wave',
  workflow: 'Workflow',
};

function label(name: IconName) {
  const key = labels[name];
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
