/** The sidebar's footer: the user's name and the month's spend, the account menu, what is new, and the way to usage and settings. */
import { api } from '../core/api';
import { compactCount } from '../core/format';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal, popover } from '../ui/overlay';
import { openSettings } from '../settings/index';
import { setTheme, storedTheme } from '../theme/theme';
import { state } from '../core/state';
import { modalHeader } from '../ui/ui';
import { openAbout } from './about';
import { openUsageBreakdown } from './usage';
import { monthCost, spendLine } from '../core/spend';
import { userAvatar } from '../ui/user-avatar';
import { pressed } from '../ui/kept-row';
import { activity } from '../ui/activity';
import { money } from '../core/locale';
import { plural } from '../core/plural';
import { showAdvanced } from '../core/prefs';

/** What changed in this version, as Vibe's /release-notes. */
const WHATS_NEW: { title: string; items: string[] }[] = [
  {
    title: 'Agents',
    items: [
      'Describe an agent in a sentence and it is drafted for you to review.',
      'Each agent keeps a notebook it updates itself, read in every chat and run.',
      'Agents hand tasks to each other; a backup model takes over when a provider fails.',
      'Spend per agent this month, with an optional monthly budget.',
    ],
  },
  {
    title: 'Chats',
    items: [
      'Apps open in a side panel beside the chat.',
      'Search (Ctrl+K) covers everything said, with highlighted matches.',
      'Use ↑ and ↓ to recall your messages, Ctrl+R to search them and Ctrl+O to collapse all activity.',
      'Your question stays at the top as you read the answer.',
      'Click the token meter to see what fills the context window. Branch a chat from its menu.',
    ],
  },
  {
    title: 'Safety and data',
    items: ['Commands that are hard to undo always ask, even in Full auto.', 'Deleted chats stay 30 days in Recently deleted; daily copies protect against damage.', 'Settings → Voice: choose speech-to-text and text-to-speech providers.'],
  },
];

export function openWhatsNew() {
  void modal((close) =>
    h(
      'div',
      { class: 'dialog-small wide whats-new' },
      modalHeader(`What's new in Cortex ${window.cortexVersion ?? ''}`, close, { flush: true }),
      WHATS_NEW.map((section) =>
        h(
          'section',
          {},
          h('h4', {}, section.title),
          h(
            'ul',
            {},
            section.items.map((item) => h('li', {}, item))
          )
        )
      )
    )
  );
}

export function renderFooter(): HTMLElement {
  const name = state.instructions.name || 'You';
  const avatar = () => userAvatar(state.instructions.name);
  // The month's spend under the name (report 04 Q7), not the provider: a model group's name
  // ("Agent programs", "Profiles") told the user nothing.
  const spend = spendLine(monthCost(state.conversations));
  const user = h('button', { class: 'user-btn' }, avatar(), h('span', { class: 'user-text' }, h('strong', {}, name), spend ? h('small', {}, spend) : null));
  user.onclick = (e) => {
    const theme = storedTheme();
    // This month's usage across every conversation, as Vibe's footer gauge.
    const usage = h(
      'button',
      {
        class: 'usage-gauge',
        title: 'Usage by model and by agent',
        on: {
          click: () => {
            close();
            openUsageBreakdown();
          },
        },
      },
      h('span', { class: 'muted' }, 'This month'),
      activity('loading')
    );
    void api
      .usageMonth()
      .then((u) => {
        // Tokens say something to who asked for advanced options; the breakdown behind this row has them for everyone.
        const figures = [showAdvanced.get() ? `${compactCount(u.tokens)} tokens` : '', u.cost > 0 ? money(u.cost) : '', plural(u.runs, { one: '{0} chat', other: '{0} chats' })].filter(Boolean);
        clear(usage, h('span', { class: 'muted' }, 'This month'), h('span', {}, ...figures.flatMap((f, i) => [i ? ' · ' : null, h('span', {}, f)])));
      })
      .catch(() => clear(usage));
    const themeNames = { light: 'Light', dark: 'Dark', system: 'System' };
    const themeBtn = (t: 'light' | 'dark' | 'system', ic: string) =>
      h(
        'button',
        {
          class: `icon-btn${theme === t ? ' active' : ''}`,
          title: themeNames[t],
          on: {
            click: () => {
              setTheme(t);
              close();
            },
          },
        },
        icon(ic, 17)
      );
    const close = popover(
      pressed(e),
      h(
        'div',
        { class: 'menu user-menu' },
        h('div', { class: 'user-head' }, avatar(), h('div', {}, h('strong', {}, name), h('small', { class: 'muted' }, 'Local profile'))),
        h('div', { class: 'menu-sep' }),
        h(
          'button',
          {
            class: 'menu-item',
            on: {
              click: () => {
                close();
                void openSettings('profile');
              },
            },
          },
          icon('settings', 16),
          h('span', {}, 'Settings'),
          h('kbd', {}, 'Ctrl+,')
        ),
        h(
          'button',
          {
            class: 'menu-item',
            on: {
              click: () => {
                close();
                void openSettings('model', 'providers-and-api-keys');
              },
            },
          },
          icon('key', 16),
          'Providers & models'
        ),
        h(
          'button',
          {
            class: 'menu-item',
            on: {
              click: () => {
                close();
                void openSettings('privacy');
              },
            },
          },
          icon('shield', 16),
          'Permissions'
        ),
        h(
          'button',
          {
            class: 'menu-item',
            on: {
              click: () => {
                close();
                openWhatsNew();
              },
            },
          },
          icon('sparkle', 16),
          "What's new"
        ),
        h('div', { class: 'menu-sep' }),
        usage,
        h('div', { class: 'theme-row' }, themeBtn('light', 'sun'), themeBtn('dark', 'moon'), themeBtn('system', 'monitor')),
        // The licence line leads to About, where the legal notices are (GPL-3.0 §5(d)).
        h(
          'button',
          {
            class: 'menu-foot muted',
            on: {
              click: () => {
                close();
                openAbout();
              },
            },
          },
          `Cortex ${window.cortexVersion ?? ''} · open source, GPL-3.0`
        )
      ),
      'above'
    );
  };
  return h('div', { class: 'sidebar-footer' }, user);
}
