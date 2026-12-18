/**
 * The rules of taking an agent's machine (R6.6) that need no page: what the control bar says
 * and offers in each state, Esc pressed twice, the countdown's line, and where a machine point
 * falls on the scaled live screen. The state itself is the backend's
 * (`toolkit/machines/control.rs`); the window only shows it and asks.
 */
import type { Control, ControlRequest } from '../core/generated/ipc';
import { plural } from '../core/plural';

/** What the control bar says in each state. */
export const CONTROL_STATE: Record<Control, string> = {
  agent: 'The agent has the machine.',
  person: 'You have the machine. The agent waits.',
  paused: 'The agent is paused.',
};

/** A control bar button. */
export interface ControlButton {
  request: ControlRequest;
  label: string;
  icon: string;
  variant: 'primary' | 'secondary';
}

const TAKE: ControlButton = { request: 'take', label: 'Take control', icon: 'hand', variant: 'primary' };

/** The buttons that fit each state. */
export function controlButtons(control: Control): ControlButton[] {
  switch (control) {
    case 'agent':
      return [TAKE, { request: 'pause', label: 'Pause', icon: 'pause', variant: 'secondary' }];
    case 'person':
      return [{ request: 'giveBack', label: 'Give back', icon: 'undo', variant: 'primary' }];
    case 'paused':
      return [TAKE, { request: 'resume', label: 'Resume', icon: 'play', variant: 'secondary' }];
  }
}

/** The longest gap between the two Esc presses that pause the agents. */
export const ESC_GAP_MS = 600;

/** A detector of Esc pressed twice: feed it every key with its time; true on the second Esc. */
export function escTwice(gap = ESC_GAP_MS): (key: string, at: number) => boolean {
  let last: number | undefined;
  return (key, at) => {
    if (key !== 'Escape') {
      last = undefined;
      return false;
    }
    if (last !== undefined && at - last <= gap) {
      last = undefined;
      return true;
    }
    last = at;
    return false;
  };
}

/** The countdown's line, `seconds` left. */
export function countdownLine(seconds: number): string {
  return plural(seconds, { one: 'Irreversible action in {0} second', other: 'Irreversible action in {0} seconds' });
}

/** What the toast says after Esc twice paused `n` agents (nothing when none). */
export function pausedLine(n: number): string {
  return n === 0 ? '' : plural(n, { one: 'Paused {0} agent.', other: 'Paused {0} agents.' });
}

/** How long the window shows a click's mark (the backend's `policy::MARK`). */
export const MARK_MS = 1200;

/**
 * Where machine point (`x`, `y`) falls inside the frame, in CSS pixels: the canvas is the
 * machine's `width` pixels wide, drawn in box `canvas` (scaled), and the frame starts at `frame`.
 */
export function markAt(x: number, y: number, width: number, canvas: { left: number; top: number; width: number; height: number }, frame: { left: number; top: number }): { left: number; top: number } | null {
  if (width <= 0 || canvas.width <= 0) return null;
  const scale = canvas.width / width;
  return { left: canvas.left - frame.left + x * scale, top: canvas.top - frame.top + y * scale };
}
