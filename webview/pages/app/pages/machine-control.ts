/**
 * Taking agents' machines, app-wide (R6.6, canonical vision §5): Esc pressed twice anywhere in
 * the app pauses every agent acting on its machine, and a review countdown for an agent whose
 * screen is not shown appears as a bar at the bottom of the window, with "Cancel". The agent's
 * page draws the rest (`agent-screen.ts`). Started once with the app.
 */
import type { ControlEvent } from '../core/generated/ipc';
import { h } from '../ui/h';
import { button } from '../ui/ui';
import { toast } from '../ui/overlay';
import { callQuiet, invoke } from '../core/call';
import { listen } from '../../../shared/tauri';
import { screenShown } from './agent-screen';
import { countdownLine, escTwice, pausedLine } from './machine-control-model';

let started = false;

/** Listens for Esc twice and for countdowns; once per window. */
export function watchMachineControl(): void {
  if (started) return;
  started = true;
  const esc = escTwice();
  // Capture: a dialog that closes on the first Esc must not swallow the second.
  window.addEventListener(
    'keydown',
    (e) => {
      if (e.repeat || !esc(e.key, e.timeStamp)) return;
      void invoke<string[]>('chat_agent_machines_pause')
        .then((paused) => {
          const line = pausedLine(paused.length);
          if (line) toast(line);
        })
        .catch(() => undefined);
    },
    true
  );

  let bar: { id: number; el: HTMLElement; timer: number } | undefined;
  const end = (which?: number) => {
    if (!bar || (which !== undefined && bar.id !== which)) return;
    window.clearInterval(bar.timer);
    bar.el.remove();
    bar = undefined;
  };
  void listen<ControlEvent>('chat://machine-control', (event) => {
    if (event.kind === 'countdownEnd') end(event.id);
    if (event.kind !== 'countdown') return;
    end();
    // The agent's own screen shows it, with the point marked.
    if (screenShown(event.agent)) return;
    let left = event.seconds;
    const line = h('strong', {}, countdownLine(left));
    const el = h(
      'div',
      { class: 'machine-countdown-bar', role: 'alert' },
      line,
      button({ label: 'Cancel', icon: 'close', size: 'sm', variant: 'danger', onClick: () => void callQuiet('chat_agent_machine_control', { id: event.agent, request: 'cancel' }) })
    );
    document.body.append(el);
    const timer = window.setInterval(() => {
      left = Math.max(0, left - 1);
      line.textContent = countdownLine(left);
    }, 1000);
    bar = { id: event.id, el, timer };
  });
}
