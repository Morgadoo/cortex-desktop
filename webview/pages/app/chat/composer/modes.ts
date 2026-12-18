/**
 * The approval modes as the pill and its menu name them: human words and one line on who decides
 * what (report 03 §5 n.º 13), for the same four modes the backend applies
 * (`cortex-kernel/approval.rs → needs_approval`). Only the words changed, not the modes.
 *
 * The pill is a Code control (UX audit R7, U3-08; roadmap R0.8): a chat elsewhere sends the
 * Chat approval setting instead, "ask before acting" unless the person chose otherwise.
 *
 * Also the thinking levels' names, which never reuse a model profile's name (the glossary's
 * one-name-per-concept rule: "Fast" is the profile, not a level).
 *
 * No DOM here: the tests import it.
 */
import type { ApprovalMode, Speed } from '../../core/api';
import type { Pillar } from '../../core/pillars';

/** The modes, in menu order; the number keys pick them while the menu is open. */
export const MODE_ORDER: ApprovalMode[] = ['auto', 'accept_edits', 'plan', 'ask'];
// `label`, not `name`: the string catalog (scripts/ui-strings.mjs) takes a `name` for code.
export const MODES: Record<ApprovalMode, { label: string; desc: string }> = {
  auto: { label: 'Does it all', desc: 'Works without asking; only steps that are hard to undo ask first' },
  accept_edits: { label: 'Edits on its own', desc: 'Changes files without asking; asks before commands and other actions' },
  plan: { label: 'Only plans', desc: 'Looks around and proposes a plan; changes nothing' },
  ask: { label: 'Asks before editing', desc: 'Asks before every change or command' },
};

/**
 * Whether the composer shows the mode pill: only in Code. Elsewhere a chat sends the Chat approval
 * setting (`core/state.ts → approvalNow`), so the pill's developer words never show in Chat.
 */
export function modePillShown(pillar: Pillar | null): boolean {
  return pillar === 'code';
}

/** The thinking levels, as the composer's menu names them, with a line each and an icon. */
export const THINKING: Record<Speed, { label: string; desc: string; icon: string }> = {
  fast: { label: 'Direct answer', desc: 'Answers straight away, without extended reasoning', icon: 'bolt' },
  low: { label: 'Think a little', desc: 'A short reasoning pass', icon: 'brain' },
  think: { label: 'Think', desc: 'Reasons longer for complex tasks', icon: 'brain' },
  deep: { label: 'Think harder', desc: 'The most reasoning, for the hardest problems; slower and costlier', icon: 'brain' },
};
export const THINKING_ORDER: Speed[] = ['fast', 'low', 'think', 'deep'];
