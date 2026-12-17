/**
 * The rules of the "Agent's screen" panel (R6.5) that need no page: when it is offered, when it
 * opens by itself, and what it says in each phase.
 */
import type { MachineState } from '../core/generated/ipc';

/** Where the panel stands. */
export type ScreenPhase = 'closed' | 'connecting' | 'live' | 'ended' | 'failed';

/** The line under the screen in each phase (empty while it is closed). */
export const SCREEN_NOTE: Record<ScreenPhase, string> = {
  closed: '',
  connecting: 'Connecting…',
  live: 'View only. Nothing you do here reaches the machine.',
  ended: 'The screen stream ended.',
  failed: 'Could not show the screen.',
};

/** The panel is offered only while the machine runs. */
export function screenOffered(state: MachineState): boolean {
  return state.state === 'running';
}

/**
 * Whether the panel opens without a click: only with the advanced setting on, only while the
 * machine runs, and once per page, so closing it is not undone by the next redraw.
 */
export function opensByItself(state: MachineState, setting: boolean, openedBefore: boolean): boolean {
  return setting && !openedBefore && screenOffered(state);
}
