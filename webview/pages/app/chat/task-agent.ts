/**
 * Who runs a code task (R3.10): Cortex's own engine, or an external agent (an ACP agent or an
 * agent program such as Claude Code) chosen when the task is made or later. A task run by an agent
 * says so above its chat's message box, with a way to change it; its turns use the agent whatever
 * the composer's model is (the backend sees to that). Also what a task's agents reported they
 * spent, as its row on the Code home shows it: the figures the agents gave, or "cost unknown".
 */
import { call, shown } from '../core/call';
import type { AgentUsage, CodeTask, Cost, ModelView } from '../core/generated/ipc';
import { sentence } from '../core/i18n';
import { plural } from '../core/plural';
import { state } from '../core/state';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal } from '../ui/overlay';
import { field } from '../ui/ui';
import { loadCodeTasks } from './code-status';

/**
 * What the chat says when an external agent's session could not go on (sent by the backend,
 * `turn/external_turn.rs`); listed here so the interface translates them.
 */
export const agentNotices = (name: string) => [`${name} cannot pick up where it left off, so it started again with a summary of this chat.`, `${name} could not pick up where it left off, so it started again with a summary of this chat.`];

/** The external agents a task can be run by now. */
export function availableAgents(): Promise<ModelView[]> {
  return call<ModelView[]>('chat_task_agents').catch(() => [] as ModelView[]);
}

/** An agent's name, from the model list, else its reference. */
export function agentName(reference: string): string {
  return state.models.find((m) => m.reference === reference)?.name ?? reference.split('/').pop() ?? reference;
}

/** The "Run by" choice: Cortex first, then the agents; `current` chosen. */
export function runBySelect(agents: ModelView[], current: string | null): HTMLSelectElement {
  const select = h(
    'select',
    { class: 'input', 'aria-label': 'Run by' },
    h('option', { value: '' }, 'Cortex'),
    agents.map((a) => h('option', { value: a.reference, class: 'no-translate' }, a.name))
  );
  select.value = current ?? '';
  return select;
}

/** The hint for Cortex (an empty value) or an external agent. */
export function runByHint(value: string): string {
  return value ? 'An external agent works in the task with its own tools and permissions.' : 'Cortex works in the task in its own sandbox, with your approval mode.';
}

/** The "Run by" field updates its hint when the selection changes. */
export function runByField(select: HTMLSelectElement): HTMLElement {
  const hint = h('small', { class: 'field-hint', 'aria-live': 'polite' }, runByHint(select.value));
  select.addEventListener('change', () => {
    hint.textContent = runByHint(select.value);
  });
  return field('Run by', select, hint);
}

/** Asks who runs `task` from now on and saves it. */
async function changeAgent(task: CodeTask) {
  const agents = await availableAgents();
  const select = runBySelect(agents, task.agent);
  let chosen: string | null | undefined;
  await modal((close) =>
    h(
      'div',
      { class: 'dialog-small task-new-dialog' },
      h('h2', {}, 'Who runs this task?'),
      runByField(select),
      h(
        'div',
        { class: 'dialog-actions' },
        h('button', { class: 'btn btn-secondary', on: { click: close } }, 'Cancel'),
        h(
          'button',
          {
            class: 'btn btn-primary',
            on: {
              click: () => {
                chosen = select.value || null;
                close();
              },
            },
          },
          'Save'
        )
      )
    )
  );
  if (chosen === undefined || chosen === task.agent) return;
  const saved = await call<CodeTask>('chat_task_set_agent', { taskId: task.id, agent: chosen }).catch(shown);
  if (saved) await loadCodeTasks();
}

/** Above a task chat's message box: the agent that runs the task, and Change. */
export function taskAgentLine(conversationId: string): HTMLElement | null {
  const task = state.codeTasks.find((t) => t.state === 'active' && t.conversations.includes(conversationId));
  if (!task?.agent) return null;
  return h(
    'div',
    { class: 'task-agent-line', role: 'status' },
    icon('terminal', 14),
    h('span', { class: 'grow' }, ...sentence('This task is run by {0}.', h('strong', { class: 'no-translate' }, agentName(task.agent)))),
    h('button', { class: 'link-btn', on: { click: () => void changeAgent(task) } }, 'Change')
  );
}

/** The interface's language, for numbers; the default where there is no page (tests). */
const numberLocale = () => globalThis.document?.documentElement.lang || undefined;

/** An amount of money as the interface's language writes it in its currency. */
function money(cost: Cost): string {
  try {
    return new Intl.NumberFormat(numberLocale(), { style: 'currency', currency: cost.currency, maximumFractionDigits: cost.amount < 1 ? 4 : 2 }).format(cost.amount);
  } catch {
    return [cost.amount.toFixed(4), cost.currency].join(' ');
  }
}

/** What a task's external agents reported they spent: the cost per currency, the tokens, and the runs that reported nothing. */
export function usageParts(usage: AgentUsage): string[] {
  const parts: string[] = [];
  if (usage.costs.length) parts.push(usage.costs.map(money).join(' + '));
  else parts.push('cost unknown');
  if (usage.tokens !== null) parts.push(`${new Intl.NumberFormat(numberLocale()).format(usage.tokens)} tokens`);
  if (usage.unmeasured && usage.unmeasured < usage.runs) parts.push(plural(usage.unmeasured, { one: 'One run not measured', other: '{0} runs not measured' }));
  return parts;
}

/** On a task's row: the agent that runs it (or last ran in it) and what the agents reported; nothing for a task Cortex alone ran. */
export function agentLine(task: CodeTask): HTMLElement | null {
  const usage = task.agentUsage;
  const last = [...(task.agentSessions ?? [])].sort((a, b) => b.at.localeCompare(a.at))[0];
  const name = task.agent ? agentName(task.agent) : last?.name;
  if (!name) return null;
  return h('span', { class: 'code-task-agent muted', title: 'What the agent reported; nothing is estimated.' }, h('span', { class: 'no-translate' }, name), usage?.runs ? usageParts(usage).map((p) => h('span', {}, p)) : null);
}
