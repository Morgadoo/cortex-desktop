/**
 * A code task's model, tokens and cost in its header (change `dogfood-fixes-1`): the dogfood could
 * not compare two runs because a task showed neither, and the model that answered was a surprise.
 * Shown in both modes: a task's cost is part of what the person decides on. Clicking it opens
 * "Usage and context".
 */
import type { UsageTotals } from '../core/api';
import { readableName } from '../core/model-list';
import { state } from '../core/state';
import { h } from '../ui/h';

/** The meter's parts: the model's name, the tokens in thousands and the cost, when known. */
export function meterParts(model: string | null, usage: UsageTotals | undefined): { name: string | null; tokens: number; cost: string | null } {
  const view = model ? state.models.find((m) => m.reference === model) : undefined;
  const name = view ? readableName(view) : model ? (model.split('/').pop() ?? model) : null;
  const tokens = usage ? Math.round((usage.inputTokens + usage.outputTokens) / 1000) : 0;
  const cost = usage && usage.cost > 0 ? `$${usage.cost.toFixed(usage.cost < 0.01 ? 4 : 2)}` : null;
  return { name, tokens, cost };
}

export function taskMeter(model: string | null, usage: UsageTotals | undefined, open: () => void): HTMLElement | null {
  const { name, tokens, cost } = meterParts(model, usage);
  if (!name && !tokens) return null;
  return h(
    'button',
    { class: 'usage-meter task-meter', title: cachedNote(usage) ?? 'Usage and context', on: { click: open } },
    name ? h('span', { class: 'no-translate' }, name) : null,
    tokens ? h('span', {}, `${tokens}k tokens`) : null,
    cost ? h('span', { class: 'no-translate' }, cost) : null
  );
}

/** How much of the input came from the provider's prompt cache, when any did. */
function cachedNote(usage: UsageTotals | undefined): string | null {
  if (!usage?.cachedTokens || !usage.inputTokens) return null;
  return `${Math.round((usage.cachedTokens / usage.inputTokens) * 100)}% of the input came from the provider's cache`;
}
