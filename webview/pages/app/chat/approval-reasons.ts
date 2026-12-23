/**
 * What an approval card says about why it asks: a call that is hard to undo, the Decisor's risk
 * score (one fixed sentence per level, so it can be translated), Auto's check, and untrusted
 * content the conversation has read. No window needed, so it is tested on its own.
 */
import type { ApprovalRequest, RiskLevel } from '../core/api';

/** A line of the card: `risk` lines carry the shield, `auto` the sparkle, `note` neither. */
export interface ReasonLine {
  style: 'risk' | 'auto' | 'note';
  text: string;
}

/**
 * Why a call asks in every mode, as the kernel says it (`cortex_kernel::approval`: `RISKY`,
 * `risk`, `Outbound::why`, `PROTECTED`, `machine_asks`). The card puts one in the slot of "This
 * asks even in the current mode: {0}."; listed here, each is interface text the page translates
 * in that slot. A test keeps this list in step with the kernel's.
 */
export const KERNEL_REASONS = [
  'it deletes files recursively',
  'it deletes folders',
  'it changes files outside the Code folder',
  'it accesses a credentials file',
  'it changes system packages',
  'it runs as administrator',
  'it formats a disk',
  'it writes raw data to a device',
  'it writes to a disk device',
  'it opens permissions on a whole tree',
  'it rewrites the remote history',
  'it discards uncommitted work',
  'it deletes untracked files',
  'it runs a downloaded script',
  'it deletes a database table',
  'it deletes a database',
  'it shuts the computer down',
  'it restarts the computer',
  'it is a fork bomb',
  'it deletes something',
  'it sends something to other people or services',
  'it spends money',
  "it touches the app's own data (its evaluations, permissions and audit log)",
  'it runs on your computer, with access to your files and the internet',
  'this computer has no sandbox for code tasks',
  "it publishes the task's work",
  'it does not say what it does',
  'it got no clear answer from its check',
] as const;

/** The Decisor's reason for raising an ask. */
export function decisorSentence(level: RiskLevel | undefined): string {
  if (level === 'destructive') return 'The Decisor asks first: this may be destructive or irreversible.';
  if (level === 'hard_to_undo') return 'The Decisor asks first: this may be hard to undo.';
  return 'The Decisor asks first: this may go beyond what you asked.';
}

/** An isolated command of the chat's folder (`Why::task`): one yes covers the next ones. */
export const TASK_SANDBOX = 'This runs isolated: only the chat’s folder can change, and there is no network. Allowing it lets the next isolated commands run without asking; you can take it back in Settings → Privacy & permissions.';

/** A command that is not isolated, when the main reason is another. */
export const ON_COMPUTER = 'It runs on your computer, with access to your files and the internet.';

function untrustedLine(sources: string[]): ReasonLine {
  return { style: 'note', text: `This chat has read content from ${sources.join(', ') || 'an untrusted source'}, so the call needs your approval.` };
}

/**
 * The card's lines, main reason first, then where a command runs. A card of the chat's approval mode also answers the
 * untrusted-content gate, so it says when the conversation read untrusted content (`untrusted`);
 * the gate's own card has that as its main reason.
 */
export function reasonLines(request: Pick<ApprovalRequest, 'reason' | 'computer' | 'untrusted'>): ReasonLine[] {
  const lines: ReasonLine[] = [];
  const reason = request.reason;
  if (reason?.kind === 'auto') lines.push({ style: 'auto', text: `Auto checked this and wants your OK: ${reason.detail ?? 'it goes beyond what you asked'}.` });
  else if (reason?.kind === 'risky') lines.push({ style: 'risk', text: `This asks even in the current mode: ${reason.detail ?? 'it is hard to undo'}.` });
  else if (reason?.kind === 'decisor') lines.push({ style: 'risk', text: decisorSentence(reason.level) });
  else if (reason?.kind === 'task') lines.push({ style: 'note', text: TASK_SANDBOX });
  else if (reason) lines.push(untrustedLine(reason.sources));
  if (request.computer) lines.push({ style: 'risk', text: ON_COMPUTER });
  if (request.untrusted) lines.push(untrustedLine(request.untrusted.sources));
  return lines;
}

/** What the local Code guard says of a call that it lets run (`tools/code_auto.rs`), beside reasons listed above. */
export const GUARD_REASON = 'this goes beyond what you asked';

/** Dynamic timeline notices from the local Code guard. */
export const codeDecisionNotices = (reason: string) => [`Allowed automatically: ${reason}`, `Blocked automatically: ${reason}`, 'No explicit risk detected'];
