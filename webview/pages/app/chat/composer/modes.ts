/**
 * The approval modes as the pill and its menu name them: human words and one line on who decides
 * what (report 03 §5 n.º 13), for the same four modes the backend applies
 * (`cortex-kernel/approval.rs → needs_approval`). Only the words changed, not the modes.
 *
 * Chat uses the shared Ask or Automatic setting; Code keeps its task-specific modes.
 *
 * Also the thinking levels' names, which never reuse a model profile's name (the glossary's
 * one-name-per-concept rule: "Fast" is the profile, not a level).
 *
 * No DOM here: the tests import it.
 */
import type { ApprovalMode, Speed } from '../../core/api';
import type { Pillar } from '../../core/pillars';
import { goesToCard } from '../approval-focus';

/** The modes, in menu order; the number keys pick them while the menu is open. */
export const MODE_ORDER: ApprovalMode[] = ['auto', 'accept_edits', 'plan', 'ask'];
// `label`, not `name`: the string catalog (scripts/ui-strings.mjs) takes a `name` for code.
export const MODES: Record<ApprovalMode, { label: string; desc: string }> = {
  auto: { label: 'Automatic', desc: 'Works in the folders you gave it. Asks before sending, publishing, paying or deleting for good, and when it is not sure' },
  accept_edits: { label: 'Edits on its own', desc: 'Changes files without asking; asks before commands that do more than read, and other actions' },
  plan: { label: 'Only plans', desc: 'Looks around and proposes a plan; changes nothing' },
  ask: { label: 'Asks before editing', desc: 'Asks before every change, and before commands that do more than read' },
};

/**
 * The modes the menu offers (change `dogfood-fixes-1`): "Asks before editing" only with advanced
 * options on, since in a code task Automatic works inside the sandbox and asks at its edge. The
 * mode in use always stays in the list.
 */
export function modeOrder(advanced: boolean, current: ApprovalMode): ApprovalMode[] {
  return MODE_ORDER.filter((m) => advanced || m !== 'ask' || m === current);
}

/**
 * Whether the mode shortcut changes the mode here. In a chat, Shift+Tab from an empty message box
 * is the person going back into the page, as it is towards an approval card; in Code, and with
 * something typed, it cycles.
 */
export function cyclesMode(e: Parameters<typeof goesToCard>[0], typed: string, code: boolean): boolean {
  return code || !goesToCard(e, typed);
}

/** Chat uses its two settings; Code has additional modes. */
export function modePillShown(pillar: Pillar | null): boolean {
  return pillar === 'code' || pillar === 'chat';
}

/** The thinking levels, as the composer's menu names them, with a line each and an icon. */
export const THINKING: Record<Speed, { label: string; desc: string; icon: string }> = {
  fast: { label: 'Direct answer', desc: 'Answers straight away, without extended reasoning', icon: 'bolt' },
  low: { label: 'Think a little', desc: 'A short reasoning pass', icon: 'brain' },
  think: { label: 'Think', desc: 'Reasons longer for complex tasks', icon: 'brain' },
  deep: { label: 'Think harder', desc: 'The most reasoning, for the hardest problems; slower and costlier', icon: 'brain' },
};
export const THINKING_ORDER: Speed[] = ['fast', 'low', 'think', 'deep'];
