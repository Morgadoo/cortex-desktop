/** The usage dialog: tokens and cost by model, project and day. */
import { invoke } from '../core/call';
import { compactCount } from '../core/format';
import { clear, h } from '../ui/h';
import { modal } from '../ui/overlay';
import { modalHeader } from '../ui/ui';
import { plural } from '../core/plural';
import { activity } from '../ui/activity';
import { money } from '../core/locale';

/** This month's usage by model and by agent (LobeHub's stats). */
export function openUsageBreakdown() {
  type Line = { name: string; chats: number; tokens: number; cost: number };
  void modal((close) => {
    const body = h('div', {}, h('div', { class: 'status-line' }, activity('loading')));
    const table = (title: string, lines: Line[]) => {
      const max = Math.max(1, ...lines.map((l) => l.tokens));
      return h(
        'div',
        { class: 'usage-table' },
        h('h3', {}, title),
        lines.length
          ? lines.map((l) =>
              h(
                'div',
                { class: 'usage-row' },
                h('span', { class: 'usage-name no-translate' }, l.name),
                h('span', { class: 'usage-bar' }, h('span', { style: { width: `${Math.max(2, (l.tokens / max) * 100)}%` } })),
                h('span', { class: 'muted' }, `${compactCount(l.tokens)} tokens`),
                h('span', { class: 'muted' }, l.cost > 0 ? money(l.cost) : '-'),
                h('span', { class: 'muted' }, plural(l.chats, { one: '{0} chat', other: '{0} chats' }))
              )
            )
          : h('p', { class: 'muted' }, 'Nothing yet this month.')
      );
    };
    void invoke<[Line[], Line[]]>('chat_usage_breakdown')
      .then(([models, agents]) => clear(body, table('By model', models), table('By agent', agents)))
      .catch((e) => clear(body, h('p', { class: 'error-text' }, String(e))));
    return h('div', { class: 'dialog-small wide' }, modalHeader('Usage this month', close, { flush: true }), h('p', { class: 'muted' }, 'Tokens and cost of the chats active this month. Cost is shown where the provider reports it.'), body);
  });
}
