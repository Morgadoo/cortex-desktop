/**
 * The full agent form's "When it runs" section: an existing agent's scheduled tasks, with "Add a
 * schedule"; for a new agent, the schedule the wizard found (U2-02), kept and saved as its task
 * once the agent is saved, or a note to add one later.
 */
import { api, newId, type Agent } from '../core/api';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { button } from '../ui/ui';
import { describe, editTask } from './tasks';
import { scheduleTask, type WizardPreset } from './agent-wizard-model';
import { reloadAgents } from './agent-list';

export interface AgentSchedules {
  el: HTMLElement;
  /** Saves the wizard's schedule as `agent`'s task, when one is still kept; call after the agent is saved. */
  savePending(agent: Agent): Promise<void>;
}

export function agentSchedules(existing: Agent | null, preset: WizardPreset | null): AgentSchedules {
  const el = h('div', { class: 'agent-schedules' });
  let pending = preset?.when ? { when: preset.when, prompt: preset.prompt } : null;
  const paint = async () => {
    if (!existing) {
      clear(
        el,
        pending
          ? h(
              'div',
              { class: 'agent-schedule' },
              icon('clock', 14),
              h('span', {}, describe(pending.when)),
              h('span', { class: 'muted' }, 'Saved with the agent'),
              button({ size: 'sm', variant: 'subtle', icon: 'close', label: 'Remove', onClick: () => ((pending = null), void paint()) })
            )
          : h('small', { class: 'muted' }, 'Add a schedule from the agent’s page once it is created, or create it with New agent.')
      );
      return;
    }
    const mine = (await api.tasks().catch(() => [])).filter((t) => t.agentId === existing.id);
    clear(
      el,
      mine.length ? mine.map((t) => h('div', { class: 'agent-schedule' }, icon('clock', 14), h('span', { class: 'run-title' }, t.title), h('span', { class: 'muted' }, t.schedule))) : h('small', { class: 'muted' }, 'Only when you ask.'),
      button({
        size: 'sm',
        variant: 'subtle',
        icon: 'plus',
        label: 'Add a schedule',
        onClick: () => void editTask(null, () => void paint(), { agentId: existing.id, title: existing.name, prompt: existing.description }),
      })
    );
  };
  void paint();
  return {
    el,
    async savePending(agent: Agent) {
      if (!pending) return;
      await api.saveTask(scheduleTask(agent, pending.when, pending.prompt || agent.description, newId(), new Date().toISOString()));
      pending = null;
      await reloadAgents().catch(() => undefined);
    },
  };
}
