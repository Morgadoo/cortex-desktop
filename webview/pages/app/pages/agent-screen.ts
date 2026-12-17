/**
 * The "Agent's screen" panel (R6.5, report 07 §6.5): the agent's machine live, view only, in the
 * Machine section of its page. The backend opens a one-use WebSocket on 127.0.0.1 for each
 * session (`toolkit/machines/stream.rs`) and drops any input on its way to the machine; noVNC
 * draws the screen and is loaded only the first time a panel opens.
 *
 * The panel closes, and its session with it, on "Hide screen", when the machine stops, and when
 * its page is left or hidden (pages are kept while hidden, so a check every two seconds looks).
 */
import type { MachineScreenSession } from '../core/generated/ipc';
import { h } from '../ui/h';
import { button } from '../ui/ui';
import { invoke } from '../core/call';
import { SCREEN_NOTE, type ScreenPhase } from './agent-screen-model';

/** What the panel uses of noVNC's RFB client. */
interface Viewer {
  viewOnly: boolean;
  scaleViewport: boolean;
  focusOnClick: boolean;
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
  readonly isOpen: () => boolean;
  open(): void;
  close(): void;
}

/** The screen panel of agent `id`; hidden until opened. `onChange` runs when it opens or closes. */
export function agentScreen(id: string, onChange: () => void): ScreenPanel {
  const frame = h('div', { class: 'agent-screen-frame' });
  const note = h('p', { class: 'muted agent-screen-note' });
  const el = h(
    'section',
    { class: 'agent-screen', hidden: true, 'aria-label': 'Agent’s screen' },
    h('div', { class: 'agent-screen-head' }, h('strong', {}, 'Agent’s screen'), h('span', { class: 'spacer' }), button({ label: 'Hide screen', icon: 'close', size: 'sm', onClick: () => close() })),
    frame,
    note
  );
  let phase: ScreenPhase = 'closed';
  let viewer: Viewer | undefined;
  let session: string | undefined;
  let watch: number | undefined;
  /** Bumped on every open and close, so a late answer of an old open is ignored. */
  let generation = 0;

  const show = (next: ScreenPhase) => {
    phase = next;
    note.textContent = SCREEN_NOTE[next];
    el.hidden = next === 'closed';
  };

  const endSession = () => {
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
        rfb.viewOnly = true;
        rfb.scaleViewport = true;
        rfb.focusOnClick = false;
        rfb.addEventListener('connect', () => mine === generation && show('live'));
        rfb.addEventListener('disconnect', () => mine === generation && phase !== 'closed' && show(phase === 'connecting' ? 'failed' : 'ended'));
        rfb.addEventListener('securityfailure', () => mine === generation && show('failed'));
        viewer = rfb;
      } catch {
        if (mine === generation) show('failed');
      }
    })();
  };

  return { el, isOpen: () => phase !== 'closed', open, close };
}
