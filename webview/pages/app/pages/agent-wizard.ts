/**
 * "New agent" as three steps (R6.7, report 03 §6): what it does, what it needs to reach (with
 * "Connect" for each connection not set up, which opens that connection's own set-up on top and
 * comes back here), and when it runs. Nothing is saved before "Create agent"; "Advanced" opens
 * the full form instead. The rules are in `agent-wizard-model.ts`; this file draws them.
 *
 * Step 2 also offers "This agent has its own computer" when Podman is ready, or a hint to connect
 * Podman (change `agent-computer-ux`); Web and Files say where they run.
 */
import { assign } from './assign-project';
import { modelOptionLabel } from '../core/model-list';
import { api, newId, type Agent } from '../core/api';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal, toast } from '../ui/overlay';
import { changed, navigate, state } from '../core/state';
import { button, modalHeader } from '../ui/ui';
import { agentNeedsLocalModel, showAdvanced } from '../core/prefs';
import { openEmailSetup } from './email-setup';
import { calendarCard, hasCalendar } from './connections/calendars';
import { openSettings } from '../settings/index';
import { avatar, reloadAgents } from './agent-list';
import { localTemplate } from './agent-templates';
import { AgentWizard, CONNECTIONS, MACHINE_BOUNDARY, type Connection, type When, type WizardPreset } from './agent-wizard-model';
import { invoke } from '../core/call';
import { openContainerEngine } from '../core/connections';
import type { ContainersStatus } from '../core/generated/ipc';
import { createMachineWhenShown } from './agent-machine';
import { activity } from '../ui/activity';

export const LABELS: Record<Connection, { name: string; what: string; icon: string }> = {
  email: { name: 'Email', what: 'Read, search and send your mail', icon: 'send' },
  calendar: { name: 'Calendar', what: 'Read your calendars and contacts', icon: 'calendar' },
  web: { name: 'Web', what: 'Search the web and read pages, from this computer', icon: 'globe' },
  files: { name: 'Files', what: 'Read and organise files in folders you allow, on this computer', icon: 'folder' },
};

const DAY_NAMES = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];

/** Whether Podman is ready for an agent's own computer. */
async function podmanReady(): Promise<boolean> {
  const status = await invoke<ContainersStatus>('chat_containers_status');
  return status.state === 'ready';
}

/** Which connections are set up now: Email's account, a calendar, a granted folder; the web needs nothing. */
export async function readiness(): Promise<Record<Connection, boolean>> {
  const [connectors, calendar] = await Promise.all([api.connectors().catch(() => []), hasCalendar()]);
  const ready = (id: string) => connectors.some((c) => c.id === id && c.enabled && c.readiness.state === 'ready');
  return { email: ready('email'), calendar, web: true, files: ready('filesystem') };
}

/** A connection's own set-up, in a dialog over the wizard; resolves when it closes. */
export async function setUp(connection: Connection): Promise<void> {
  if (connection === 'email') {
    const manifest = (await api.connectors()).find((c) => c.id === 'email');
    if (manifest) await openEmailSetup(manifest);
    return;
  }
  if (connection === 'files') return openSettings('privacy', 'files');
  if (connection === 'calendar') {
    const body = h('div', {});
    const open = modal((close) => h('div', { class: 'dialog-small wide' }, modalHeader('Calendar', close, { flush: true }), body), true);
    clear(body, await calendarCard());
    return open;
  }
}

/** Opens the wizard, at `template` when given; resolves when it closes, created or not. */
export function agentWizard(openFullForm: (preset: WizardPreset, saved: () => void) => void, template?: Agent, projectId?: string): Promise<void> {
  const wizard = new AgentWizard({
    needs: (text, tools) => api.agentNeeds(text, tools, agentNeedsLocalModel.get()),
    draft: (text) => api.draftAgent(text),
    ready: readiness,
    connect: setUp,
    saveAgent: async (agent) => {
      state.agents = await api.saveAgent({ ...agent, projectIds: undefined });
      changed();
      if (projectId) await assign('agentIds', agent.id, projectId);
    },
    saveTask: (task) => api.saveTask(task),
    podman: podmanReady,
    createMachine: createMachineWhenShown,
    newId,
    now: () => new Date().toISOString(),
  });
  const templates: Agent[] = [];
  if (projectId) wizard.projectIds = [projectId];
  if (template) wizard.chooseTemplate(template);
  return modal((close) => {
    const steps = h('ol', { class: 'wizard-steps' });
    const body = h('div', { class: 'wizard-body' });
    const error = h('p', { class: 'error-text', role: 'alert' });
    const back = button({ label: 'Back', onClick: () => (wizard.back(), draw()) });
    const next = button({ variant: 'primary', label: 'Next', onClick: () => void go() });
    const advanced = button({
      variant: 'subtle',
      label: 'Advanced',
      title: 'Every setting of the agent, in the full form',
      onClick: async () => {
        const preset = await wizard.preset();
        if (!advanced.isConnected) return;
        const remember = preset.back;
        preset.back = (description, instructions) => {
          remember?.(description, instructions);
          draw();
        };
        openFullForm(preset, close);
      },
    });
    const text = h('textarea', { class: 'input textarea', rows: 4, placeholder: 'e.g. Every morning, read my email and tell me what is urgent.' });
    text.addEventListener('input', () => {
      wizard.setText(text.value);
      next.disabled = !wizard.canGoOn();
    });
    text.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) void go();
    });
    const templateList = h('div', { class: 'wizard-templates' });

    const busy = (on: boolean, label: string) => {
      advanced.disabled = on;
      back.disabled = on;
      next.disabled = on;
      next.replaceChildren(on ? activity('loading') : '', label);
    };

    async function go() {
      if (advanced.disabled || !wizard.canGoOn()) return;
      error.textContent = '';
      try {
        if (wizard.step === 3) {
          busy(true, 'Creating…');
          const agent = await wizard.create();
          void reloadAgents().catch(() => undefined);
          toast(`${agent.name} joined your workforce.`);
          close();
          navigate({ kind: 'agent', id: agent.id });
          return;
        }
        if (wizard.step === 1) busy(true, 'Reading…');
        await wizard.next();
      } catch (e) {
        error.textContent = String(e);
      }
      draw();
    }

    const stepOne = () => {
      if (text.value !== wizard.text) text.value = wizard.text;
      paintTemplates();
      return [h('label', { class: 'field-label' }, 'What should the agent do?'), text, h('div', { class: 'field-label' }, 'Or start from a ready-made agent'), templateList];
    };

    const paintTemplates = () =>
      clear(
        templateList,
        templates.map((t) =>
          h(
            'button',
            {
              type: 'button',
              class: `wizard-template${wizard.template?.id === t.id ? ' on' : ''}`,
              title: t.description,
              'aria-pressed': String(wizard.template?.id === t.id),
              on: {
                click: () => {
                  wizard.chooseTemplate(wizard.template?.id === t.id ? null : t);
                  text.value = wizard.text;
                  next.disabled = !wizard.canGoOn();
                  paintTemplates();
                },
              },
            },
            avatar(t),
            h('span', { class: 'agent-name' }, t.name)
          )
        )
      );

    const connectionCard = (c: Connection) => {
      const label = LABELS[c];
      const ticked = wizard.ticked.has(c);
      const ready = wizard.ready[c];
      const suggested = wizard.needs.some((n) => n.connection === c && !n.sure);
      const box = h('input', { type: 'checkbox', checked: ticked, 'aria-label': label.name });
      box.addEventListener('change', () => {
        wizard.toggle(c);
        draw();
      });
      const connect = button({
        size: 'sm',
        variant: ticked ? 'primary' : 'secondary',
        icon: 'plug',
        label: `Connect ${label.name}`,
        onClick: async () => {
          await wizard.connect(c);
          draw();
        },
      });
      return h(
        'div',
        { class: `wizard-connection${ticked ? ' on' : ''}`, 'data-connection': c },
        box,
        h('span', { class: 'wizard-connection-icon' }, icon(label.icon, 18)),
        h('div', { class: 'grow' }, h('strong', {}, label.name), h('small', { class: 'muted' }, suggested ? 'Suggested from your description' : label.what)),
        ready ? h('span', { class: 'status-badge ok' }, icon('check', 12), 'Ready') : connect
      );
    };

    /** "This agent has its own computer": a tickable card with Podman ready, else how to get it. */
    const machineCard = () => {
      if (!wizard.podmanReady) {
        return h(
          'p',
          { class: 'hint wizard-machine-hint' },
          icon('monitor', 14),
          h('span', {}, 'An agent can have its own computer, with a browser it uses like a person. It needs Podman.'),
          button({
            size: 'sm',
            variant: 'subtle',
            icon: 'plug',
            label: 'Connect Podman',
            onClick: () => {
              close();
              openContainerEngine();
            },
          })
        );
      }
      const box = h('input', { type: 'checkbox', checked: wizard.machine, 'aria-label': 'This agent has its own computer' });
      box.addEventListener('change', () => {
        wizard.toggleMachine();
        draw();
      });
      return h(
        'label',
        { class: `wizard-connection wizard-machine${wizard.machine ? ' on' : ''}` },
        box,
        h('span', { class: 'wizard-connection-icon' }, icon('monitor', 18)),
        h(
          'div',
          { class: 'grow' },
          h('strong', {}, 'This agent has its own computer'),
          h('small', { class: 'muted' }, 'A private computer in a container on this PC, with its own browser and files. You watch its screen and can take over. Nothing of yours is in it.')
        )
      );
    };

    const stepTwo = () => {
      const available = CONNECTIONS.filter((c) => wizard.available(c));
      const offered = available.filter((c) => wizard.offered(c));
      const others = available.filter((c) => !wizard.offered(c));
      return [
        machineCard(),
        wizard.machine ? h('p', { class: 'hint' }, MACHINE_BOUNDARY) : null,
        h('p', { class: 'muted' }, 'Ticked connections are given to the agent. Connect what is not set up yet, then come back here.'),
        offered.length ? h('div', { class: 'wizard-connections' }, offered.map(connectionCard)) : h('p', { class: 'muted' }, 'Your description needs no connection.'),
        others.length
          ? h(
              'div',
              { class: 'wizard-more' },
              h('span', { class: 'muted small' }, 'Add another:'),
              others.map((c) =>
                button({
                  size: 'sm',
                  variant: 'subtle',
                  icon: 'plus',
                  label: LABELS[c].name,
                  onClick: () => {
                    wizard.toggle(c);
                    draw();
                  },
                })
              )
            )
          : null,
      ];
    };

    const stepThree = () => {
      const current = wizard.when;
      const monthly = wizard.suggested?.kind === 'monthly' ? wizard.suggested : null;
      const weekdays = wizard.suggested?.kind === 'weekly' && wizard.suggested.days.length > 1 ? wizard.suggested : null;
      const kind = whenOption(current);
      const time = h('input', { class: 'input small', type: 'time', value: current && 'time' in current ? current.time : '08:00' });
      const day = h(
        'select',
        { class: 'input small' },
        DAY_NAMES.map((d, i) => h('option', { value: String(i), selected: current?.kind === 'weekly' && current.days[0] === i }, d))
      );
      const dayField = h('div', {}, h('label', { class: 'field-label' }, 'Day'), day);
      const timeField = h('div', {}, h('label', { class: 'field-label' }, 'Time'), time);
      const pick = () => {
        const value = (body.querySelector('input[name="agent-when"]:checked') as HTMLInputElement | null)?.value ?? 'ask';
        const t = time.value || '08:00';
        const chosen: When =
          value === 'daily'
            ? { kind: 'daily', time: t }
            : value === WEEKDAYS && weekdays
              ? { ...weekdays, time: t }
              : value === 'weekly'
                ? { kind: 'weekly', days: [Number(day.value)], time: t }
                : value === 'monthly' && monthly
                  ? { ...monthly, time: t }
                  : null;
        wizard.when = chosen;
        work.hidden = !chosen;
        dayField.hidden = value !== 'weekly';
        timeField.hidden = value === 'ask';
      };
      const option = (value: string, label: string) => {
        const radio = h('input', { type: 'radio', name: 'agent-when', value, checked: kind === value });
        radio.addEventListener('change', pick);
        return h('label', { class: 'wizard-when' }, radio, h('span', {}, label));
      };
      time.addEventListener('change', pick);
      day.addEventListener('change', pick);
      dayField.hidden = kind !== 'weekly';
      timeField.hidden = kind === 'ask';
      const missing = wizard.missing();
      // Which model its runs use, for those who choose (U2-08); the default otherwise.
      const model = h(
        'select',
        { class: 'input small', 'aria-label': 'Model' },
        h('option', { value: '' }, 'The default model'),
        state.models.map((m) => h('option', { value: m.reference, selected: wizard.model === m.reference }, modelOptionLabel(m)))
      );
      model.addEventListener('change', () => (wizard.model = model.value || null));
      const task = h('textarea', { class: 'input textarea', rows: 2 }, wizard.taskPrompt);
      task.addEventListener('input', () => (wizard.taskPrompt = task.value));
      const work = h('label', { class: 'field-label', hidden: !wizard.when }, 'What should run each time?', task);
      return [
        wizard.suggested ? h('p', { class: 'muted wizard-suggested' }, icon('sparkle', 14), h('span', {}, 'Chosen from your description. Change it if you like.')) : null,
        h(
          'div',
          { class: 'wizard-whens', role: 'radiogroup' },
          option('ask', 'Only when I ask'),
          option('daily', 'Every day'),
          weekdays ? option(WEEKDAYS, 'Every weekday') : null,
          option('weekly', 'Every week'),
          monthly ? option('monthly', 'Every month') : null
        ),
        h('div', { class: 'freq-row' }, dayField, timeField),
        work,
        showAdvanced.get() ? h('div', {}, h('label', { class: 'field-label' }, 'Model'), model) : null,
        missing.map((c) => h('p', { class: 'hint' }, icon('info', 14), h('span', {}, `${LABELS[c].name} is not connected yet. Connect it before the agent first needs it.`))),
      ];
    };

    function draw() {
      clear(
        steps,
        ['What it does', 'What it needs', 'When'].map((label, i) =>
          h('li', { class: i + 1 === wizard.step ? 'on' : i + 1 < wizard.step ? 'done' : '', 'aria-current': i + 1 === wizard.step ? 'step' : undefined }, h('span', { class: 'wizard-step-n' }, String(i + 1)), label)
        )
      );
      clear(body, ...(wizard.step === 1 ? stepOne() : wizard.step === 2 ? stepTwo() : stepThree()));
      back.hidden = wizard.step === 1;
      busy(false, wizard.step === 3 ? 'Create agent' : 'Next');
      next.disabled = !wizard.canGoOn();
      if (wizard.step === 1) setTimeout(() => text.focus());
    }

    void api
      .agentTemplates()
      .then((list) => {
        templates.push(...list.map(localTemplate));
        if (wizard.step === 1) paintTemplates();
      })
      .catch(() => undefined);
    draw();
    return h('div', { class: 'dialog-small wide agent-wizard' }, modalHeader('New agent', close, { flush: true }), steps, body, error, h('div', { class: 'dialog-actions' }, advanced, h('span', { class: 'spacer' }), back, next));
  }, true);
}

/** The step-3 option a schedule is shown as: a weekly one on several days is "Every weekday". */
function whenOption(when: When): string {
  if (!when) return 'ask';
  if (when.kind === 'weekly' && when.days.length > 1) return WEEKDAYS;
  return when.kind;
}

/** The value of the "Every weekday" option. */
const WEEKDAYS = 'weekdays';
