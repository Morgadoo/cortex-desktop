/**
 * What the restore points of an agent machine's disk say on the agent's page (R6.13), without
 * the page: what made each point, its title and date, the total, the sentences that confirm
 * going back, deleting and destroying, the refusal for a full disk, and the choices of the
 * advanced settings. Kept apart so it is tested without a window.
 */
import type { AutoPoints, PointTrigger, RestorePoint } from '../core/generated/ipc';
import { dateLabel, timeLabel } from '../core/clock';
import { fileSize } from '../core/format';
import { plural } from '../core/plural';

/** What made a point, as its row says it. */
export const TRIGGER_LABEL: Record<PointTrigger, string> = {
  manual: 'By you',
  giveBack: 'When you gave the machine back',
  beforeRun: 'Before the agent started',
  beforeRestore: 'Before going back',
};

/** A point's title: the person's name for it, or what made it. */
export function pointTitle(point: RestorePoint): string {
  return point.name || TRIGGER_LABEL[point.trigger];
}

/** When a point was made, as the interface language writes a day, with the time. */
export function pointWhen(point: RestorePoint, language: string): string {
  const at = new Date(point.createdAt);
  if (Number.isNaN(at.getTime())) return '';
  const two = (n: number) => String(n).padStart(2, '0');
  // The day where the person is, not UTC's.
  const day = `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
  return `${dateLabel(day, language)} ${timeLabel(at)}`;
}

/** The line under the list: how many points, and the size of the homes they hold. */
export function totalLine(points: RestorePoint[]): string {
  const bytes = points.reduce((sum, p) => sum + p.bytes, 0);
  return plural(points.length, { one: '{0} restore point, {1} in total', other: '{0} restore points, {1} in total' }, fileSize(bytes));
}

/** What going back to a point made at `when` loses, for the confirmation. */
export function goBackBody(agent: string, when: string): string[] {
  return [
    `Everything in the home folder of ${agent}’s machine goes back to how it was on ${when}. Files, downloads and sign-ins from after that are lost.`,
    'The current state is saved as a restore point first, so you can undo this. The machine stops while it goes back, and anything the agent is doing there ends.',
  ];
}

/** What the destroy confirmation adds for a machine with `count` restore points. */
export function destroyNote(count: number): string {
  return count ? plural(count, { one: 'Its restore point is deleted too.', other: 'Its {0} restore points are deleted too.' }) : '';
}

/** Why a point was not made, or the machine did not go back: too little free space. */
export function lowSpaceText(free: number, needed: number): string {
  return `Not enough free disk space: ${fileSize(free)} free, ${fileSize(needed)} needed. Free some space or delete restore points, then try again.`;
}

/** When the app makes restore points by itself (advanced), in the order shown. */
export const AUTO_OPTIONS: { value: AutoPoints; label: string }[] = [
  { value: 'off', label: 'Never' },
  { value: 'risky', label: 'At risky moments' },
  { value: 'everyRun', label: 'Before every chat' },
];

/** What each choice means, under the setting. */
export function autoNote(auto: AutoPoints): string {
  switch (auto) {
    case 'off':
      return 'No automatic restore points. Going back still saves the current state first.';
    case 'risky':
      return 'When you give the machine back after taking control, and before the agent’s first action of a chat if the machine has network.';
    case 'everyRun':
      return 'When you give the machine back after taking control, and before the agent’s first action of every chat.';
  }
}

/** How many automatic points a machine may keep (the backend's `KEEP_RANGE`); 5 by default. */
export const KEEP_CHOICES = [1, 3, 5, 10, 20];

/** The choice shown for a stored `keep`: itself when offered, else the nearest one above. */
export function keepChoice(keep: number): number {
  return KEEP_CHOICES.find((n) => n >= keep) ?? KEEP_CHOICES[KEEP_CHOICES.length - 1]!;
}
