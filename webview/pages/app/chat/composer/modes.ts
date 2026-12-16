/**
 * The approval modes as the pill and its menu name them: human words and one line on who decides
 * what (report 03 §5 n.º 13), for the same four modes the backend applies
 * (`cortex-kernel/approval.rs → needs_approval`). Only the words changed, not the modes.
 *
 * No DOM here: the tests import it.
 */
import type { ApprovalMode } from '../../core/api';

/** The modes, in menu order; the number keys pick them while the menu is open. */
export const MODE_ORDER: ApprovalMode[] = ['auto', 'accept_edits', 'plan', 'ask'];
// `label`, not `name`: the string catalog (scripts/ui-strings.mjs) takes a `name` for code.
export const MODES: Record<ApprovalMode, { label: string; desc: string }> = {
  auto: { label: 'Does it all', desc: 'Works without asking; only steps that are hard to undo ask first' },
  accept_edits: { label: 'Edits on its own', desc: 'Changes files without asking; asks before commands and other actions' },
  plan: { label: 'Only plans', desc: 'Looks around and proposes a plan; changes nothing' },
  ask: { label: 'Asks before editing', desc: 'Asks before every change or command' },
};
