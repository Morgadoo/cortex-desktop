/** What stands among the steps and is not the answer: a thought, and what the reply said before Cortex checked the work. */
import { activity } from '../ui/activity';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { markdown } from '../ui/markdown';
import { hidePseudoCalls } from './pseudo-calls';

export function seconds(ms: number | undefined): string {
  if (ms === undefined || ms < 950) return '';
  const s = Math.round(ms / 1000);
  return s < 60 ? `${s}s` : `${Math.floor(s / 60)}m ${s % 60}s`;
}

export function thoughtTitle(ms: number | undefined): string {
  const took = seconds(ms);
  return took ? `Thought for ${took}` : 'Thought';
}

/** Thoughts the person opened, by group and step, so a redraw while it streams keeps them open. */
const thoughtsOpen = new Set<string>();

/**
 * A thought among other steps: its title, and the model's raw thinking folded under it (change
 * `parallel-work-clarity`): a reasoning model's notes to itself are long and in its own words, so
 * they open only when the person asks.
 */
export function renderReasoning(text: string, live: boolean, duration: number | undefined, key: string): HTMLElement {
  const raw = h('details', { class: 'step-raw reasoning-raw', open: thoughtsOpen.has(key) });
  raw.addEventListener('toggle', () => (raw.open ? thoughtsOpen.add(key) : thoughtsOpen.delete(key)));
  raw.append(h('summary', { class: 'app-text' }, 'Show the thinking'), h('div', { class: 'reasoning-text' }, text.trim()));
  return h(
    'div',
    { class: 'step' },
    h('div', { class: 'step-row' }, h('span', { class: 'step-icon' }, live ? activity('thinking') : icon('checkCircle', 16)), h('span', { class: `step-title${live ? ' shimmer' : ''}` }, live ? 'Thinking' : thoughtTitle(duration))),
    h('div', { class: 'step-content' }, raw)
  );
}

export const EARLIER_ANSWER = 'An earlier version of the answer';

/** What the reply said before Cortex checked the work and it answered again. */
export function renderDraft(text: string, key: string, sources: () => ReadonlySet<string>): HTMLElement {
  const raw = h('details', { class: 'step-raw', open: thoughtsOpen.has(key) });
  raw.addEventListener('toggle', () => (raw.open ? thoughtsOpen.add(key) : thoughtsOpen.delete(key)));
  raw.append(h('summary', { class: 'app-text' }, 'Show what it said'), h('div', { class: 'markdown' }, markdown(hidePseudoCalls(text), { fold: true, sources })));
  return h('div', { class: 'step' }, h('div', { class: 'step-row' }, h('span', { class: 'step-icon' }, icon('checkCircle', 16)), h('span', { class: 'step-title' }, EARLIER_ANSWER)), h('div', { class: 'step-content' }, raw));
}
