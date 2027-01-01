/**
 * The agent's machine on its page (R6.3): its state, the buttons that fit it (create, start,
 * stop, destroy), the image build's steps while it runs, the live screen and the bar that takes
 * the machine while it runs (R6.5 and R6.6, `agent-screen.ts`), its network and approved domains
 * (R6.12, `agent-machine-network.ts`), the restore points of its disk (R6.13,
 * `agent-machine-points.ts`), and, under advanced options, whether its screen opens by itself. Podman is asked when the section is drawn and after each
 * action, never in the background.
 */
import type { Agent, MachineImageEvent, MachineStart, MachineState } from '../core/generated/ipc';
import { clear, h } from '../ui/h';
import { confirmDialog, toast } from '../ui/overlay';
import { button, switchInput } from '../ui/ui';
import { call, invoke } from '../core/call';
import { openContainerEngine } from '../core/connections';
import { state } from '../core/state';
import { agentScreenOpensByItself, showAdvanced } from '../core/prefs';
import { interfaceLanguage } from '../core/i18n';
import { listen } from '../../../shared/tauri';
import { reloadAgents } from './agent-list';
import { agentScreen } from './agent-screen';
import { opensByItself, screenOffered } from './agent-screen-model';
import { machineNetwork } from './agent-machine-network';
import { MACHINE_BOUNDARY } from './agent-wizard-model';
import { machinePoints } from './agent-machine-points';
import { destroyNote } from './agent-machine-points-model';
import { MACHINE_STATE, machineActions, machineNote, refusalText, stepLine, type MachineAction } from './agent-machine-model';
import { activity } from '../ui/activity';

const ACTION: Record<MachineAction, { label: string; icon: string; variant: 'primary' | 'secondary' | 'danger' }> = {
  create: { label: 'Create machine', icon: 'monitor', variant: 'primary' },
  start: { label: 'Start', icon: 'play', variant: 'primary' },
  stop: { label: 'Stop', icon: 'stop', variant: 'secondary' },
  destroy: { label: 'Destroy', icon: 'trash', variant: 'danger' },
};

/** Agents whose machine the wizard asked for: made when their page is first shown. */
const toCreate = new Set<string>();

/** Has agent `id`'s machine made as its page opens, showing each build step there. */
export function createMachineWhenShown(id: string): void {
  toCreate.add(id);
}

/** The Machine section of agent `id`'s page. */
/** `rows`: the agent's other machine rows (web sign-ins, files and packages), drawn at the card's foot. */
export function agentMachine(id: string, rows: HTMLElement | null = null): HTMLElement {
  const badge = h('span', {});
  const note = h('p', { class: 'muted agent-machine-note' });
  const boundary = h('p', { class: 'hint', hidden: true }, MACHINE_BOUNDARY);
  const progress = h('p', { class: 'muted agent-machine-step', hidden: true });
  const actions = h('div', { class: 'agent-machine-actions' });
  const options = h('div', { class: 'agent-machine-options' });
  const screen = agentScreen(id, () => draw(current));
  const network = machineNetwork(id);
  const points = machinePoints(id, (now) => draw(now));
  const el = h(
    'section',
    { class: 'agent-machine' },
    h('div', { class: 'agent-machine-head' }, h('div', { class: 'section-title' }, 'Machine'), badge),
    note,
    boundary,
    progress,
    actions,
    screen.bar,
    screen.el,
    network.el,
    points.el,
    options,
    rows
  );
  const advanced = h('details', {}, h('summary', {}, 'Advanced'), el);
  let busy = false;
  let screenOpenedBefore = false;

  const agent = (): Agent | undefined => state.agents.find((a) => a.id === id);

  let current: MachineState = { state: 'none' };
  const draw = (now: MachineState) => {
    current = now;
    if (now.state === 'building' || agent()?.machine) advanced.open = true;
    const look = MACHINE_STATE[now.state];
    // Building or starting: the machine's own loader, the halo, in its badge.
    clear(badge, h('span', { class: `status-badge tone-${look.tone}` }, now.state === 'building' || busy ? activity('machine', 12) : null, look.label));
    note.textContent = machineNote(now);
    boundary.hidden = !agent()?.machine;
    progress.hidden = now.state !== 'building' || !progress.textContent;
    // The live screen and its control bar end with the machine.
    screen.bar.hidden = !screenOffered(now);
    if (!screenOffered(now)) screen.close();
    else if (opensByItself(now, agentScreenOpensByItself.get(), screenOpenedBefore)) openScreen();
    const showScreen = screenOffered(now) && !screen.isOpen() ? button({ label: 'Show screen', icon: 'monitor', size: 'sm', onClick: openScreen }) : null;
    clear(actions, [
      ...machineActions(now).map((action) => button({ label: ACTION[action].label, icon: ACTION[action].icon, variant: ACTION[action].variant, size: 'sm', disabled: busy, onClick: () => void run(action) })),
      ...(showScreen ? [showScreen] : []),
      ...(now.state === 'unavailable' ? [button({ label: 'Connect Podman', icon: 'plug', size: 'sm', onClick: openContainerEngine })] : []),
    ]);
    drawOptions(now);
  };

  function openScreen() {
    screenOpenedBefore = true;
    screen.open();
  }

  /** The screen's advanced option: whether it opens by itself while the machine runs. */
  const screenOption = () =>
    h(
      'div',
      { class: 'setting-row' },
      h('div', {}, h('strong', {}, 'Open the screen when the machine runs'), h('small', { class: 'muted' }, 'Shows its screen as soon as you open this page. Off by default: the screen streams only when you ask.')),
      switchInput(agentScreenOpensByItself.get(), (on) => agentScreenOpensByItself.set(on))
    );

  /** The advanced options: whether the screen opens by itself. The network is always shown. */
  const drawOptions = (now: MachineState) => {
    network.el.hidden = now.state === 'none' || now.state === 'unavailable' || !agent()?.machine;
    points.el.hidden = network.el.hidden || now.state === 'building';
    clear(options, now.state !== 'none' && showAdvanced.get() ? screenOption() : null);
  };

  const refresh = async () => {
    void network.refresh();
    void points.refresh();
    try {
      draw(await invoke<MachineState>('chat_agent_machine', { id }));
    } catch (e) {
      draw({ state: 'error', message: String(e) });
    }
  };

  /** Runs a command that may build the image first, showing each build step meanwhile. */
  const withSteps = async <T>(command: 'chat_agent_machine_create' | 'chat_agent_machine_start'): Promise<T> => {
    const stop = await listen<MachineImageEvent>('chat://machine-image', (event) => {
      const line = stepLine(event);
      if (!line) return;
      progress.textContent = line;
      draw({ state: 'building' });
    });
    try {
      return await call<T>(command, { id });
    } finally {
      stop();
      progress.textContent = '';
    }
  };

  const run = async (action: MachineAction) => {
    if (busy) return;
    const name = agent()?.name ?? '';
    if (action === 'destroy') {
      const body = [`${name}’s machine and everything in its home folder will be removed. The agent stays.`, destroyNote(points.count())].filter(Boolean);
      if (!(await confirmDialog('Destroy machine?', body, 'Destroy'))) return;
    }
    busy = true;
    draw(action === 'create' ? { state: 'building' } : current);
    let result: MachineState | undefined;
    try {
      if (action === 'create') {
        result = await withSteps<MachineState>('chat_agent_machine_create');
      } else if (action === 'start') {
        const started = await withSteps<MachineStart>('chat_agent_machine_start');
        if (started.outcome === 'refused') toast(refusalText(started.running, interfaceLanguage()), 'error');
        else result = started.state;
      } else if (action === 'stop') {
        screen.close();
        result = await call<MachineState>('chat_agent_machine_stop', { id });
      } else {
        screen.close();
        result = await call<MachineState>('chat_agent_machine_destroy', { id });
        toast('Machine destroyed.');
      }
      // A failed create leaves the agent without a machine: say why before the state resets.
      if (result?.state === 'error') toast(machineNote(result), 'error');
      if (result?.state === 'unavailable') toast(machineNote(result), 'error');
      if (action === 'create' || action === 'destroy') await reloadAgents();
    } catch {
      // Already shown.
    } finally {
      busy = false;
    }
    await refresh();
  };

  // Asked for in the wizard: made now, where its steps show.
  if (toCreate.delete(id)) void run('create');
  else void refresh();
  return agent()?.machine ? el : advanced;
}
