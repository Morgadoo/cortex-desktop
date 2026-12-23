/**
 * The restore points of the agent machine's disk on its page (R6.13, decision C10): the list
 * with what made each one, "Create restore point", "Go back to this point" with its
 * confirmation and undo, delete, and, under advanced options, when the app makes points by
 * itself and how many it keeps. Podman is asked when the section is drawn, after each action
 * and when who holds the machine changes, never on a timer.
 */
import type { AutoPoints, ControlEvent, MachineState, PointOutcome, RestoreOutcome, RestorePoint, RestoreSettings } from '../core/generated/ipc';
import { clear, h } from '../ui/h';
import { confirmDialog, promptText, toast, undoToast } from '../ui/overlay';
import { button, iconButton } from '../ui/ui';
import { call, invoke } from '../core/call';
import { state } from '../core/state';
import { showAdvanced } from '../core/prefs';
import { fileSize } from '../core/format';
import { interfaceLanguage } from '../core/i18n';
import { plural } from '../core/plural';
import { UNDO_MS } from '../core/undo';
import { listen } from '../../../shared/tauri';
import { reloadAgents } from './agent-list';
import { AUTO_OPTIONS, KEEP_CHOICES, TRIGGER_LABEL, autoNote, goBackBody, keepChoice, lowSpaceText, pointTitle, pointWhen, totalLine } from './agent-machine-points-model';

const DEFAULTS: RestoreSettings = { auto: 'risky', keep: 5 };

/**
 * The section for agent `id`'s machine. `refresh` asks the backend again, `count` is how many
 * points the last answer had, and `onWentBack` hears the machine's state after going back.
 */
export function machinePoints(id: string, onWentBack: (state: MachineState) => void): { el: HTMLElement; refresh: () => Promise<void>; count: () => number } {
  const el = h('div', { class: 'agent-points' });
  let points: RestorePoint[] | null = null;
  let busy = '';

  const agent = () => state.agents.find((a) => a.id === id);
  const settings = (): RestoreSettings => agent()?.machine?.restore ?? DEFAULTS;

  const refresh = async () => {
    try {
      points = await invoke<RestorePoint[]>('chat_agent_machine_points', { id });
    } catch {
      points = null;
    }
    draw();
  };

  /** Runs one change with the buttons off and `label` shown, then asks for the list again. */
  const working = async (label: string, work: () => Promise<void>) => {
    if (busy) return;
    busy = label;
    draw();
    try {
      await work();
    } catch {
      // Already shown.
    } finally {
      busy = '';
    }
    await refresh();
  };

  const create = async () => {
    const name = await promptText('Create restore point', '', 'Name (optional)', 'Create');
    if (name === null) return;
    await working('Creating the restore point…', async () => {
      const made = await call<PointOutcome>('chat_agent_machine_point_create', { id, name });
      if (made.outcome === 'lowSpace') toast(lowSpaceText(made.free, made.needed), 'error');
      else toast('Restore point created.');
    });
  };

  const goBack = async (point: RestorePoint) => {
    const when = pointWhen(point, interfaceLanguage());
    if (!(await confirmDialog('Go back to this point?', goBackBody(agent()?.name ?? '', when), 'Go back'))) return;
    await working('Going back…', async () => {
      const went = await call<RestoreOutcome>('chat_agent_machine_point_restore', { id, number: point.number });
      if (went.outcome === 'lowSpace') {
        toast(lowSpaceText(went.free, went.needed), 'error');
        return;
      }
      onWentBack(went.state);
      const undo = went.undo;
      undoToast('The machine went back to the restore point.', () => void undoTo(undo), UNDO_MS);
    });
  };

  /** Undo of going back: to the point made just before it, without asking again. */
  const undoTo = (number: number) =>
    working('Going back…', async () => {
      const went = await call<RestoreOutcome>('chat_agent_machine_point_restore', { id, number });
      if (went.outcome === 'lowSpace') toast(lowSpaceText(went.free, went.needed), 'error');
      else {
        onWentBack(went.state);
        toast('Undone: the machine is as it was before going back.');
      }
    });

  const remove = async (point: RestorePoint) => {
    const title = pointTitle(point);
    if (!(await confirmDialog('Delete restore point?', `“${title}” from ${pointWhen(point, interfaceLanguage())} will be deleted. You will not be able to go back to it.`))) return;
    await working('Deleting…', async () => {
      await call('chat_agent_machine_point_delete', { id, number: point.number });
    });
  };

  const row = (point: RestorePoint) => {
    const bin = iconButton({ icon: 'trash', title: 'Delete restore point', size: 'sm', onClick: () => void remove(point) });
    bin.disabled = Boolean(busy);
    return h(
      'li',
      { class: 'agent-points-row' },
      h(
        'div',
        { class: 'agent-points-what' },
        h('strong', {}, pointTitle(point)),
        // What made it is its own element, so it is shown in the interface's language.
        h('small', { class: 'muted agent-points-meta' }, h('span', {}, `${pointWhen(point, interfaceLanguage())} · ${fileSize(point.bytes)}`), point.name ? h('span', {}, TRIGGER_LABEL[point.trigger]) : null)
      ),
      button({ label: 'Go back to this point', icon: 'undo', size: 'sm', variant: 'secondary', disabled: Boolean(busy), onClick: () => void goBack(point) }),
      bin
    );
  };

  const save = (next: RestoreSettings) => {
    void call('chat_agent_machine_restore_settings', { id, settings: next })
      .then(() => reloadAgents())
      .then(draw)
      .catch(() => undefined);
  };

  /** Advanced: when the app makes points by itself, and how many of those it keeps. */
  const options = () => {
    const now = settings();
    const auto = h(
      'select',
      { class: 'input input-sm', 'aria-label': 'Automatic restore points' },
      AUTO_OPTIONS.map((o) => h('option', { value: o.value, selected: o.value === now.auto }, o.label))
    );
    auto.addEventListener('change', () => save({ ...now, auto: auto.value as AutoPoints }));
    const kept = keepChoice(now.keep);
    const keep = h(
      'select',
      { class: 'input input-sm', 'aria-label': 'Automatic restore points to keep' },
      KEEP_CHOICES.map((n) => h('option', { value: String(n), selected: n === kept }, plural(n, { one: 'Keep the last one', other: 'Keep the last {0}' })))
    );
    keep.addEventListener('change', () => save({ ...now, keep: Number(keep.value) }));
    return h(
      'div',
      { class: 'agent-points-options' },
      h('div', { class: 'agent-points-option' }, h('div', {}, h('strong', {}, 'Automatic restore points'), h('small', { class: 'muted' }, autoNote(now.auto))), auto),
      h(
        'div',
        { class: 'agent-points-option' },
        h('div', {}, h('strong', {}, 'Automatic restore points to keep'), h('small', { class: 'muted' }, 'The oldest automatic ones are removed first. The ones you create stay until you delete them.')),
        keep
      ),
      h('small', { class: 'muted' }, 'Each size is the home folder’s at that point. On a disk that shares unchanged data (Btrfs, XFS), a restore point takes less.')
    );
  };

  function draw() {
    if (!points) {
      clear(el);
      return;
    }
    clear(
      el,
      h('div', { class: 'agent-points-head' }, h('strong', {}, 'Restore points'), button({ label: 'Create restore point', icon: 'plus', size: 'sm', variant: 'secondary', disabled: Boolean(busy), onClick: () => void create() })),
      h('p', { class: 'muted agent-points-note', role: 'status' }, busy || (points.length ? totalLine(points) : 'A restore point keeps the machine’s home folder as it is now, so you can go back to it if something breaks.')),
      points.length ? h('ul', { class: 'agent-points-list' }, points.map(row)) : null,
      showAdvanced.get() ? options() : null
    );
  }

  // The app makes a point when the person gives the machine back: the list follows who holds
  // the machine. The first event after the page is gone ends the listener.
  let stop: (() => void) | null = null;
  void listen<ControlEvent>('chat://machine-control', (event) => {
    if (!el.isConnected) return stop?.();
    if (event.kind === 'state' && event.agent === id && !busy) void refresh();
  }).then((unlisten) => (stop = unlisten));

  return { el, refresh, count: () => points?.length ?? 0 };
}
