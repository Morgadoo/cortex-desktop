import type { UsageTotals } from '../core/api';
import { h } from '../ui/h';
import { showContext } from './chat-settings';
import { chatUsage } from './usage';

/** Tokens, cost and how full the model's window is, for the conversation header. */
export function usageMeter(id: string, live: { usage: UsageTotals; window: number } | undefined, stored: UsageTotals | undefined): HTMLElement | null {
  const usage = live?.usage ?? stored;
  if (!usage || !(usage.inputTokens || usage.outputTokens)) return null;
  const pct = live?.window ? Math.min(100, Math.round((usage.contextTokens / live.window) * 100)) : null;
  const { label, cost } = chatUsage(usage);
  return h(
    'button',
    { class: 'usage-meter', title: 'Usage and context', on: { click: () => void showContext(id) } },
    pct !== null ? h('span', { class: 'ring', style: { '--pct': String(pct) } }) : null,
    h('span', {}, label),
    cost ? h('span', { class: 'no-translate' }, cost) : null
  );
}
