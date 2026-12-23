/** How a plan is drawn: as a step of the reply, and as one line above the running reply. */
import type { Part } from '../core/api';
import type { LiveTurn } from '../core/state';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { latestPlan, planProgress, type PlanState, planState } from './plan-state';

/** A plan's steps: the ones the model ticked, and the one under way while that can be said. */
function renderChecklist({ steps, current }: PlanState): HTMLElement {
  return h(
    'div',
    { class: 'checklist' },
    steps.map((s, i) => {
      const status = s.status === 'done' ? 'done' : i === current ? 'in_progress' : 'pending';
      return h('div', { class: `check-item ${status}` }, h('span', { class: 'check-box' }, status === 'done' ? icon('check', 12) : status === 'in_progress' ? h('span', { class: 'check-dot' }) : null), h('span', {}, s.text));
    })
  );
}

/** A plan update: how far the plan is, and its list under the latest one of the reply. */
export function renderPlanStep(parts: Part[], index: number, live: boolean): HTMLElement {
  const plan = planState(parts, index, live);
  return h(
    'div',
    { class: 'step' },
    h('div', { class: 'step-row' }, h('span', { class: 'step-icon' }, icon('check', 16)), h('span', { class: 'step-title' }, h('span', {}, 'Plan'), ' · ', h('span', {}, planProgress(plan)))),
    index === latestPlan(parts) ? h('div', { class: 'step-content' }, renderChecklist(plan)) : null
  );
}

/** The running reply's plan above the transcript: how far it is and the step under way. It opens on the list. */
export class PlanPanel {
  readonly el = h('details', { class: 'plan-panel' });
  /** What the line shows, so it is redrawn only when that changes. */
  private key = '';

  get shown(): boolean {
    return this.key !== '';
  }

  update(live: LiveTurn | undefined) {
    const at = live && !live.error ? latestPlan(live.parts) : -1;
    const plan = live && at >= 0 ? planState(live.parts, at, true) : null;
    const key = plan ? JSON.stringify(plan) : '';
    if (key === this.key) return;
    this.key = key;
    const step = plan && plan.current !== null ? plan.steps[plan.current]!.text : '';
    clear(
      this.el,
      plan && [h('summary', { class: 'plan-head' }, h('span', {}, 'Plan'), h('span', { class: 'muted' }, planProgress(plan)), step ? h('span', { class: 'plan-current no-translate', dir: 'auto' }, step) : null), renderChecklist(plan)]
    );
    this.el.classList.toggle('visible', this.shown);
  }
}
