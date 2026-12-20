/** Shared visual treatment for work states and scheduled or archived items. */
import { WORK_LABEL, WORK_MEANING, type WorkState } from '../core/work-state';
import { h } from './h';
import { icon, type IconName } from './icons';
export const statuses = {
  working: ['play', 'running', WORK_LABEL.working],
  needsYou: ['hand', 'needs', WORK_LABEL.needsYou],
  toReview: ['eye', 'review', WORK_LABEL.toReview],
  done: ['checkCircle', 'merged', WORK_LABEL.done],
  interrupted: ['close', 'failed', 'Failed'],
  queued: ['wait', 'queued', WORK_LABEL.queued],
  scheduled: ['calendar', 'scheduled', 'Scheduled'],
  archived: ['archive', 'archived', 'Archived'],
} satisfies Record<WorkState | 'scheduled' | 'archived', [IconName, string, string]>;
export function statusChip(state: keyof typeof statuses, title?: string, shortLabel?: string) {
  const [glyph, tone, label] = statuses[state];
  return h('span', { class: `task-badge app-text visual-status ${tone}`, title: title ?? (state === 'scheduled' || state === 'archived' ? label : WORK_MEANING[state]) }, icon(glyph, 13), h('span', {}, shortLabel ?? label));
}
