/**
 * What the agent page's Machine section says and offers for each state of the machine (R6.3),
 * without the page: the labels, the buttons each state allows, the build's step line, and the
 * sentence that refuses a third machine. Kept apart so it is tested without a window.
 */
import type { MachineImageEvent, MachineState } from '../core/generated/ipc';
import { blockedSentence } from '../core/privado';

export type MachineAction = 'create' | 'start' | 'stop' | 'destroy';

/** The badge for each state: its label and tone (the design system's `tone-*`; `muted` has no colour of its own). */
export const MACHINE_STATE: Record<MachineState['state'], { label: string; tone: 'muted' | 'accent' | 'success' | 'danger' }> = {
  none: { label: 'No machine', tone: 'muted' },
  unavailable: { label: 'Unavailable', tone: 'muted' },
  building: { label: 'Building', tone: 'accent' },
  stopped: { label: 'Stopped', tone: 'muted' },
  running: { label: 'Running', tone: 'success' },
  error: { label: 'Error', tone: 'danger' },
};

/** The buttons a state offers, in the order they show. */
export function machineActions(state: MachineState): MachineAction[] {
  switch (state.state) {
    case 'none':
      return ['create'];
    case 'stopped':
      return ['start', 'destroy'];
    case 'running':
      return ['stop', 'destroy'];
    case 'error':
      return ['start', 'destroy'];
    case 'building':
    case 'unavailable':
      return [];
  }
}

/** The line under the badge: what the state means for the person. */
export function machineNote(state: MachineState): string {
  switch (state.state) {
    case 'none':
      return 'A computer of its own: a desktop with a browser, in a container on this computer. The first time, it downloads about 1.4 GB.';
    case 'unavailable':
      return 'Machines need Podman on Linux. Set it up in Connections → Podman / Docker.';
    case 'building':
      return 'Preparing the machine’s image. The first time takes a few minutes.';
    case 'stopped':
      return 'Its files stay until you destroy it.';
    case 'running':
      return 'Its desktop and browser are on.';
    case 'error':
      return blockedSentence(state.message) ?? state.message;
  }
}

/** A build step as one line: `Step 2 of 9: RUN dnf …`; empty for the closing event. */
export function stepLine(event: MachineImageEvent): string {
  return event.kind === 'step' ? `Step ${event.step} of ${event.total}: ${event.instruction}` : '';
}

/** `Intl.ListFormat`, which the project's TypeScript library setting does not declare yet. */
type ListFormat = new (language: string, options: { style: string; type: string }) => { format(items: string[]): string };

/** Names as a list in the interface's language: "Ana and Bruno", "Ana e Bruno". */
export function nameList(names: string[], language: string): string {
  const List = (Intl as unknown as { ListFormat?: ListFormat }).ListFormat;
  try {
    if (List) return new List(language, { style: 'long', type: 'conjunction' }).format(names);
  } catch {
    // An unknown language: the plain list below.
  }
  return names.join(', ');
}

/** Why a machine did not start: the limit of two (decision C11), naming who uses the places. */
export function refusalText(running: string[], language: string): string {
  return `Only two machines can run at once, and ${nameList(running, language)} are running. Stop one to start this one.`;
}
