/**
 * The running reply's plan, one line above the transcript: how far it is and the step under way.
 * It opens on the same list the reply shows.
 */
import type { LiveTurn } from '../core/state';
import { clear, h } from '../ui/h';
import { latestPlan, planProgress, planState } from './plan-state';
import { renderChecklist } from './transcript';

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
