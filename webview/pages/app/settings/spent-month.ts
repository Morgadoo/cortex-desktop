/**
 * "Spent this month" (change `settings-plain-words`): the sum the sidebar's foot shows, where people
 * look for it, with the breakdown one click away.
 */
import { money } from '../core/locale';
import { monthCost } from '../core/spend';
import { navigate, state } from '../core/state';
import { h } from '../ui/h';
import { button } from '../ui/ui';
import { row } from './row';

export function spentMonthRow(close: () => void): HTMLElement {
  const cost = monthCost(state.conversations);
  const open = () => {
    close();
    navigate({ kind: 'page', page: 'performance' });
  };
  return row(
    'Spent this month',
    // Zero is also what a model without a known price adds, so "$0.00" would say too much.
    cost > 0 ? 'Added up from your chats, where the price of the model is known. Models on this computer cost nothing.' : 'No known cost. Models on this computer cost nothing.',
    h('div', { class: 'row-actions' }, cost > 0 ? h('strong', { class: 'no-translate' }, money(cost)) : null, button({ label: 'See details', size: 'sm', title: 'Usage by model and by agent', onClick: open }))
  );
}
