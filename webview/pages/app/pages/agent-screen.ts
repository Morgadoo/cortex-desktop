/**
 * The "Agent's screen" panel (R6.5, report 07 §6.5): the agent's machine live, in the Machine
 * section of its page, and the control bar that takes it (R6.6). The backend opens a one-use
 * WebSocket on 127.0.0.1 for each session (`toolkit/machines/stream.rs`) and decides, for every
 * message, whether the person's keys and pointer reach the machine: only after "Take control",
 * a state the backend keeps. noVNC draws the screen and is loaded only the first time a panel
 * opens; its clicks always go to the bridge, which drops them (and pauses an acting agent) unless
 * the person holds the machine.
 *
 * Over the screen the panel marks where the agent is about to click and shows the review
 * countdown before an irreversible action, from `chat://machine-control`.
 *
 * The panel closes, and its session with it, on "Hide screen", when the machine stops, and when
 * its page is left or hidden (pages are kept while hidden, so a check every two seconds looks).
 */
import type { Control, ControlEvent, ControlRequest, MachineScreenSession } from '../core/generated/ipc';
import { clear, h } from '../ui/h';
import { button } from '../ui/ui';
import { call, invoke } from '../core/call';
import { listen } from '../../../shared/tauri';
import { SCREEN_NOTE, type ScreenPhase } from './agent-screen-model';
import { CONTROL_STATE, MARK_MS, controlButtons, countdownLine, markAt } from './machine-control-model';
import { activity } from '../ui/activity';

/** What the panel uses of noVNC's RFB client. */
interface Viewer {
  viewOnly: boolean;
  scaleViewport: boolean;
  focusOnClick: boolean;
  focus(): void;
  blur(): void;
  disconnect(): void;
  addEventListener(type: 'connect' | 'disconnect' | 'securityfailure', listener: () => void): void;
}
type ViewerClass = new (target: HTMLElement, url: string, options: { shared: boolean }) => Viewer;

/** The noVNC bundle `scripts/build-webview.mjs` writes; a variable, so the bundler leaves it alone. */
const NOVNC_URL = '/vendor/novnc.js';
let viewerClass: Promise<ViewerClass> | undefined;

function loadViewer(): Promise<ViewerClass> {
  viewerClass ??= (import(NOVNC_URL) as Promise<{ RFB: ViewerClass }>).then((m) => m.RFB);
  // A failed load may be retried the next time the panel opens.
  viewerClass.catch(() => {
    viewerClass = undefined;
  });
  return viewerClass;
}

export interface ScreenPanel {
  readonly el: HTMLElement;
  /** The control bar: who holds the machine and the buttons that fit; shown while it runs. */
  readonly bar: HTMLElement;
  readonly isOpen: () => boolean;
  open(): void;
  close(): void;
}

/** Whether agent `id`'s screen is shown now: the app-wide countdown bar stays out of its way. */
export function screenShown(id: string): boolean {
  const el = document.querySelector<HTMLElement>(`.agent-screen[data-agent="${CSS.escape(id)}"]`);
  return !!el && !el.hidden && el.offsetParent !== null;
}

/** The screen panel of agent `id`; hidden until opened. `onChange` runs when it opens or closes. */
export function agentScreen(id: string, onChange: () => void): ScreenPanel {
  const layer = h('div', { class: 'agent-screen-layer', 'aria-live': 'polite' });
  const frame = h('div', { class: 'agent-screen-frame' });
  const note = h('p', { class: 'muted agent-screen-note' });
  const el = h(
    'section',
    { class: 'agent-screen', hidden: true, 'aria-label': 'Agent’s screen', 'data-agent': id },
    h('div', { class: 'agent-screen-head' }, h('strong', {}, 'Agent’s screen'), h('span', { class: 'spacer' }), button({ label: 'Hide screen', icon: 'close', size: 'sm', onClick: () => close() })),
    h('div', { class: 'agent-screen-stage' }, frame, layer),
    note
  );
  const barState = h('span', { class: 'agent-control-state' });
  const barButtons = h('div', { class: 'agent-control-actions' });
  const bar = h('div', { class: 'agent-control', role: 'group', 'aria-label': 'Control of the machine', hidden: true }, barState, barButtons);
  let phase: ScreenPhase = 'closed';
  let control: Control = 'agent';
  let viewer: Viewer | undefined;
  let session: string | undefined;
  let watch: number | undefined;
  /** Bumped on every open and close, so a late answer of an old open is ignored. */
  let generation = 0;

  // While the agent holds the machine, the wheel scrolls this page. noVNC would take it and
  // send it to the bridge, which counts a wheel as the person stepping in and pauses the agent:
  // scrolling past the screen paused a working agent. Stopped here, in the capture phase, the
  // event never reaches noVNC's canvas and the page scrolls as usual.
  frame.addEventListener(
    'wheel',
    (event) => {
      if (control !== 'person') event.stopPropagation();
    },
    { capture: true }
  );

  const show = (next: ScreenPhase) => {
    phase = next;
    const text = next === 'live' && control === 'person' ? 'Your keys and clicks reach the machine.' : SCREEN_NOTE[next];
    note.replaceChildren(...(next === 'connecting' ? [activity('machine'), ' '] : []), text);
    el.hidden = next === 'closed';
  };

  /** The viewer takes the keyboard only while the person holds the machine. */
  const applyControl = (now: Control) => {
    control = now;
    clear(barState, CONTROL_STATE[now]);
    bar.dataset.control = now;
    clear(
      barButtons,
      controlButtons(now).map((b) => button({ label: b.label, icon: b.icon, variant: b.variant, size: 'sm', onClick: () => void ask(b.request) }))
    );
    if (viewer) {
      viewer.focusOnClick = now === 'person';
      if (now === 'person') viewer.focus();
      else viewer.blur();
    }
    if (phase !== 'closed') show(phase);
  };

  const ask = async (request: ControlRequest) => {
    // Taking the machine needs its screen in front of the person.
    if (request === 'take') open();
    try {
      applyControl(await call<Control>('chat_agent_machine_control', { id, request }));
    } catch {
      // Already shown.
    }
  };

  /** Where machine point (x, y) falls on the stage, or null before the screen is drawn. */
  const at = (x: number, y: number) => {
    const canvas = frame.querySelector('canvas');
    if (!canvas || phase !== 'live') return null;
    return markAt(x, y, canvas.width, canvas.getBoundingClientRect(), frame.getBoundingClientRect());
  };

  const place = (node: HTMLElement, x: number, y: number) => {
    const p = at(x, y);
    if (!p) return false;
    node.style.left = `${p.left}px`;
    node.style.top = `${p.top}px`;
    layer.append(node);
    return true;
  };

  let countdown: { id: number; el: HTMLElement; timer: number } | undefined;
  const endCountdown = (which?: number) => {
    if (!countdown || (which !== undefined && countdown.id !== which)) return;
    window.clearInterval(countdown.timer);
    countdown.el.remove();
    layer.querySelectorAll('.agent-mark-target').forEach((m) => m.remove());
    countdown = undefined;
  };

  const startCountdown = (event: Extract<ControlEvent, { kind: 'countdown' }>) => {
    endCountdown();
    if (phase !== 'live') return;
    let left = event.seconds;
    const line = h('strong', {}, countdownLine(left));
    const box = h('div', { class: 'agent-countdown', role: 'alert' }, line, button({ label: 'Cancel', icon: 'close', size: 'sm', variant: 'danger', onClick: () => void ask('cancel') }));
    if (event.x !== null && event.y !== null) place(h('span', { class: 'agent-mark agent-mark-target' }), event.x, event.y);
    layer.append(box);
    const timer = window.setInterval(() => {
      left = Math.max(0, left - 1);
      line.textContent = countdownLine(left);
    }, 1000);
    countdown = { id: event.id, el: box, timer };
  };

  const onEvent = (event: ControlEvent) => {
    if (event.agent !== id) return;
    if (event.kind === 'state') applyControl(event.control);
    else if (event.kind === 'mark') {
      const mark = h('span', { class: 'agent-mark' });
      if (place(mark, event.x, event.y)) window.setTimeout(() => mark.remove(), MARK_MS);
    } else if (event.kind === 'countdown') startCountdown(event);
    else endCountdown(event.id);
  };

  let unlisten: (() => void) | undefined;
  void listen<ControlEvent>('chat://machine-control', (event) => {
    if (!bar.isConnected && !el.isConnected && unlisten) {
      unlisten();
      return;
    }
    onEvent(event);
  }).then((stop) => (unlisten = stop));
  // Where the machine stands now (another page may have changed it).
  void invoke<Control>('chat_agent_machine_control', { id })
    .then(applyControl)
    .catch(() => applyControl('agent'));

  const endSession = () => {
    endCountdown();
    viewer?.disconnect();
    viewer = undefined;
    if (session) void invoke('chat_agent_machine_screen_close', { session }).catch(() => undefined);
    session = undefined;
    frame.replaceChildren();
  };

  const close = () => {
    if (phase === 'closed') return;
    generation += 1;
    window.clearInterval(watch);
    endSession();
    show('closed');
    onChange();
  };

  const open = () => {
    if (phase !== 'closed') return;
    const mine = ++generation;
    show('connecting');
    onChange();
    // A page that is left or hidden ends its stream.
    watch = window.setInterval(() => {
      if (!el.isConnected || el.offsetParent === null) close();
    }, 2000);
    void (async () => {
      try {
        const [opened, RFB] = await Promise.all([invoke<MachineScreenSession>('chat_agent_machine_screen', { id }), loadViewer()]);
        if (mine !== generation) {
          void invoke('chat_agent_machine_screen_close', { session: opened.session }).catch(() => undefined);
          return;
        }
        session = opened.session;
        const rfb = new RFB(frame, opened.url, { shared: true });
        // Input goes to the bridge, which alone decides whether it reaches the machine.
        rfb.viewOnly = false;
        rfb.scaleViewport = true;
        rfb.focusOnClick = control === 'person';
        rfb.addEventListener('connect', () => mine === generation && show('live'));
        rfb.addEventListener('disconnect', () => mine === generation && phase !== 'closed' && show(phase === 'connecting' ? 'failed' : 'ended'));
        rfb.addEventListener('securityfailure', () => mine === generation && show('failed'));
        viewer = rfb;
      } catch {
        if (mine === generation) show('failed');
      }
    })();
  };

  return { el, bar, isOpen: () => phase !== 'closed', open, close };
}
