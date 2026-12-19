/**
 * A code task's model, tokens and cost in its header (change `dogfood-fixes-1`): the dogfood could
 * not compare two runs because a task showed neither, and the model that answered was a surprise.
 * Shown in both modes: a task's cost is part of what the person decides on. Clicking it opens
 * "Usage and context".
 */
import type { UsageTotals } from '../core/api';
import { readableName } from '../core/model-list';
import { PROFILE_LABEL, profileOf } from '../core/profiles';
import { state } from '../core/state';
import { h } from '../ui/h';

/** The meter's parts: the model's name, the tokens in thousands and the cost, when known. */
export function meterParts(model: string | null, usage: UsageTotals | undefined): { name: string | null; profile: boolean; tokens: number; cost: string | null } {
  const view = model ? state.models.find((m) => m.reference === model) : undefined;
  const profile = profileOf(model);
  const name = profile ? PROFILE_LABEL[profile] : view ? readableName(view) : model ? (model.split('/').pop() ?? model) : null;
  const tokens = usage ? Math.round((usage.inputTokens + usage.outputTokens) / 1000) : 0;
  const charged = usage ? usage.cost + (usage.estimatedCost ?? 0) : 0;
  const cost = usage && charged > 0 ? `${usage.estimatedCost > 0 ? '≈ ' : ''}$${charged.toFixed(charged < 0.01 ? 4 : 2)}` : null;
  return { name, profile: Boolean(profile), tokens, cost };
}

export function taskMeter(model: string | null, usage: UsageTotals | undefined, open: () => void): HTMLElement | null {
  const { name, profile, tokens, cost } = meterParts(model, usage);
  if (!name && !tokens) return null;
  return h(
    'button',
    { class: 'usage-meter task-meter', title: cachedNote(usage) ?? 'Usage and context', on: { click: open } },
    // A profile's name is interface text ("Equilibrado"); a model's is not translated.
    name ? h('span', { class: profile ? '' : 'no-translate' }, name) : null,
    tokens ? h('span', {}, `${tokens}k tokens`) : null,
    cost ? h('span', { class: 'no-translate' }, cost) : null
  );
}

/** How much of the input came from the provider's prompt cache, when any did. */
function cachedNote(usage: UsageTotals | undefined): string | null {
  if (!usage?.cachedTokens || !usage.inputTokens) return null;
  return `${Math.round((usage.cachedTokens / usage.inputTokens) * 100)}% of the input came from the provider's cache`;
}
