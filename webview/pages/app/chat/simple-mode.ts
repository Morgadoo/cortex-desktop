/**
 * What the chat shows in simple mode ("Show advanced options" off) and in advanced mode: the
 * entries of the + menu, the header and the conversation menu, by id and in order. The renderers
 * build their elements and draw the ids given here, so "what does simple mode show" is answered,
 * and tested, in one place (report 04 §3.6).
 *
 * No DOM here: the tests import it.
 */
import type { Part } from '../core/api';
import type { Segment } from './transcript';

/** The surfaces that differ between the modes. */
export type Surface = 'plus' | 'header' | 'conversation';

const SIMPLE = {
  // Reports 03 §5 n.º 6 and 04 §3.6 (files, folder, project), plus 03 §6's "Web" control.
  plus: ['upload', 'folders', 'projects', 'web-search', 'more'],
  // `code` is a Code session's Files, Terminal and Changes: in Code they always show.
  header: ['title', 'code', 'share'],
  conversation: ['rename', 'pin', 'move', 'share-export', 'archive', 'delete'],
} as const satisfies Record<Surface, readonly string[]>;

const ADVANCED = {
  plus: ['upload', 'recent', 'improve', 'folders', 'skills', 'knowledge', 'connectors', 'projects', 'libraries', 'workflows', 'chats', 'canvas', 'image', 'tools', 'reset'],
  header: ['title', 'code', 'debug', 'usage', 'outline', 'bookmarks', 'outputs', 'pin', 'share'],
  conversation: ['rename', 'pin', 'move', 'branch', 'agent', 'select', 'markdown', 'link', 'beside', 'window', 'pdf', 'image', 'json', 'settings', 'unread', 'tags', 'archive', 'delete'],
} as const satisfies Record<Surface, readonly string[]>;

/** Every entry id of a surface, in either mode. */
export type EntryId<S extends Surface> = (typeof SIMPLE)[S][number] | (typeof ADVANCED)[S][number];

/**
 * What ⋯ under an answer lists, in order. The row itself is the same in every mode and in Code:
 * copy, regenerate, good and bad. Twelve icons in a row could not be told apart.
 */
export const ANSWER_MENU = ['fold', 'bookmark', 'decision', 'edit', 'branch', 'translate', 'actions', 'read-aloud', 'vault'] as const;

/** Keep every advanced action reachable without flattening the conversation menu. */
export function conversationGroups() {
  const exports = ['markdown', 'pdf', 'image', 'json', 'link'] as const;
  const secondary = moreOf('conversation').filter((id) => !exports.some((key) => key === id));
  return { exports, secondary };
}

/** The entries a surface shows, in order. */
export function visible<S extends Surface>(surface: S, advanced: boolean): readonly EntryId<S>[] {
  return (advanced ? ADVANCED : SIMPLE)[surface];
}

/** What simple mode's More… (the + menu) adds: the advanced entries not already shown, in advanced order. */
export function moreOf<S extends Surface>(surface: S): EntryId<S>[] {
  const shown = new Set<string>(SIMPLE[surface]);
  return (ADVANCED[surface] as readonly EntryId<S>[]).filter((id) => !shown.has(id));
}

/**
 * Steps with which Cortex only gets itself ready: finding its own tools, making room, reading back
 * what it kept. They say nothing about what the person asked for, so only advanced options show them.
 */
const PREPARATION: ReadonlySet<string> = new Set(['find_tools', 'unload_tools', 'context_status', 'fold_context', 'read_tool_output', 'tool_results__read']);

/** Whether a call to the tool `name` is left out of the transcript. */
export function hidesStep(name: string, advanced: boolean): boolean {
  return !advanced && PREPARATION.has(name);
}

/** The position of the newest part of a reply that is drawn, or -1. */
export function lastShown(parts: readonly Part[], advanced: boolean): number {
  let at = parts.length - 1;
  while (at >= 0 && leavesOut(parts[at]!, advanced)) at -= 1;
  return at;
}

/** The newest part of a reply that is not a thought. None: the model was stopped before it said or did anything, so its message has no answer yet. */
export function newestWork(parts: readonly Part[]): Part | undefined {
  return parts.filter((p) => p.kind !== 'reasoning').pop();
}

/** Said after every command that runs in Automatic without a reason to stop: it tells the person nothing. */
const NOTHING_TO_SAY = /^Allowed automatically: No explicit risk detected$/;

/** Whether `part` is something that the transcript leaves out. */
export function leavesOut(part: Part, advanced: boolean): boolean {
  if (part.kind === 'notice') return NOTHING_TO_SAY.test(part.text);
  return part.kind === 'tool' && hidesStep(part.name, advanced);
}

/**
 * A finished answer's activity as one line (report 03 §5 n.º 14): every activity group merged
 * into one, at the place of the first; the parts shown on their own keep their order.
 */
export function collapseActivity(segments: Segment[]): Segment[] {
  const indices: number[] = [];
  const out: Segment[] = [];
  for (const segment of segments) {
    if (segment.kind === 'part') out.push(segment);
    else {
      if (!indices.length) out.push({ kind: 'group', indices });
      indices.push(...segment.indices);
    }
  }
  return out;
}
