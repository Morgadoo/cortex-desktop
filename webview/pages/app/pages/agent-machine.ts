/**
 * The agent's machine on its page (R6.3): its state, the buttons that fit it (create, start,
 * stop, destroy), the image build's steps while it runs, and, under advanced options, whether
 * the machine may reach the internet. Podman is asked when the section is drawn and after each
 * action, never in the background.
 */
import type { Agent, MachineImageEvent, MachineStart, MachineState } from '../core/generated/ipc';
import { clear, h } from '../ui/h';
import { confirmDialog, toast } from '../ui/overlay';
import { button, switchInput } from '../ui/ui';
import { call, invoke } from '../core/call';
import { state } from '../core/state';
import { showAdvanced } from '../core/prefs';
import { interfaceLanguage } from '../core/i18n';
import { listen } from '../../../shared/tauri';
import { reloadAgents } from './agent-list';
import { MACHINE_STATE, machineActions, machineNote, refusalText, stepLine, type MachineAction } from './agent-machine-model';

const ACTION: Record<MachineAction, { label: string; icon: string; variant: 'primary' | 'secondary' | 'danger' }> = {
  create: { label: 'Create machine', icon: 'monitor', variant: 'primary' },
  start: { label: 'Start', icon: 'play', variant: 'primary' },
  stop: { label: 'Stop', icon: 'stop', variant: 'secondary' },
  destroy: { label: 'Destroy', icon: 'trash', variant: 'danger' },
};

/** The Machine section of agent `id`'s page. */
export function agentMachine(id: string): HTMLElement {
  const badge = h('span', {});
  const note = h('p', { class: 'muted agent-machine-note' });
  const progress = h('p', { class: 'muted agent-machine-step', hidden: true });
  const actions = h('div', { class: 'agent-machine-actions' });
  const options = h('div', { class: 'agent-machine-options' });
  const el = h('section', { class: 'agent-machine' }, h('div', { class: 'agent-machine-head' }, h('div', { class: 'section-title' }, 'Machine'), badge), note, progress, actions, options);
  let busy = false;

  const agent = (): Agent | undefined => state.agents.find((a) => a.id === id);

  let current: MachineState = { state: 'none' };
  const draw = (now: MachineState) => {
    current = now;
    const look = MACHINE_STATE[now.state];
    clear(badge, h('span', { class: `status-badge tone-${look.tone}` }, look.label));
    note.textContent = machineNote(now);
    progress.hidden = now.state !== 'building' || !progress.textContent;
    clear(
      actions,
      machineActions(now).map((action) => button({ label: ACTION[action].label, icon: ACTION[action].icon, variant: ACTION[action].variant, size: 'sm', disabled: busy, onClick: () => void run(action) }))
    );
    drawOptions(now);
  };

  /** The network switch: an advanced option, also shown while it is on so nobody misses it. */
  const drawOptions = (now: MachineState) => {
    const machine = agent()?.machine;
    if (!machine || now.state === 'none' || (!showAdvanced.get() && !machine.network)) {
      clear(options);
      return;
    }
    const toggle = switchInput(machine.network, (on) => {
      void call('chat_agent_machine_network', { id, on })
        .then(() => reloadAgents())
        .then(() => {
          toast(on ? 'Internet on. It applies the next time the machine starts.' : 'Internet off. It applies the next time the machine starts.');
          drawOptions(now);
        })
        .catch(() => undefined);
    });
    clear(options, h('div', { class: 'setting-row' }, h('div', {}, h('strong', {}, 'Internet in its machine'), h('small', { class: 'muted' }, 'Pages it opens can then send what it types to any site. Off by default.')), toggle));
  };

  const refresh = async () => {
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
    if (action === 'destroy' && !(await confirmDialog('Destroy machine?', `${name}’s machine and everything in its home folder will be removed. The agent stays.`, 'Destroy'))) return;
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
        result = await call<MachineState>('chat_agent_machine_stop', { id });
      } else {
        result = await call<MachineState>('chat_agent_machine_destroy', { id });
        toast('Machine destroyed.');
      }
      // A failed create leaves the agent without a machine: say why before the state resets.
      if (result?.state === 'error') toast(result.message, 'error');
      if (result?.state === 'unavailable') toast(machineNote(result), 'error');
      if (action === 'create' || action === 'destroy') await reloadAgents();
    } catch {
      // Already shown.
    } finally {
      busy = false;
    }
    await refresh();
  };

  void refresh();
  return el;
}
