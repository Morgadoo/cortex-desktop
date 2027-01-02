/**
 * What an approval card says about why it asks: the rule's reason, the Decisor's risk score (one
 * fixed sentence per level) and untrusted content the conversation has read. Every sentence is
 * the app's own, so it can be translated; a model's words never get here. No window needed, so it
 * is tested on its own.
 */
import type { ApprovalRequest, RiskLevel } from '../core/api';

/** A line of the card: `risk` lines carry the shield, `note` lines do not. */
export interface ReasonLine {
  style: 'risk' | 'note';
  text: string;
}

/**
 * Why a call asks, as the kernel says it (`cortex_kernel::approval`: `RISKY`, `risk`,
 * `Outbound::why`, `PROTECTED`, `machine_asks`; `approval::decide`: `Reason::why`, `Raised::why`).
 * The card puts one in the slot of "This asks even in the current mode: {0}."; listed here, each
 * is interface text the page translates in that slot. A test keeps this list in step with the
 * kernel's, and the card shows nothing that is not in it.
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
  'this chat has read content from outside since you let it work on this computer',
  "it publishes the task's work",
  'it does not say what it does',
  'it would run on this computer, where nothing isolates it',
  'it can use the network',
  'it acts on a website',
  'this chat has read content from somewhere else since you let it act there',
  'this chat has read content from outside since you let it send messages and act on websites by itself',
  'it is not a web address',
  "it sets another agent to work, with that agent's own permissions",
  'Cortex cannot tell what it does',
  'this agent asks first before using it',
  'you chose to be asked more often',
  'it sends or pays, or it does not say what it does',
  'the reviewer model you chose wants you to look at it',
  'it got no clear answer from its check',
  'it cannot be undone, because the folder is too big for a restore point (over 20,000 files or 2 GB, or a file over 256 MB)',
  'it cannot be undone, because the file is too big for a restore point (over 256 MB)',
  'it cannot be undone, because there is no space left for a restore point',
  'it cannot be undone, because Cortex could not read a file it has to save first',
  'it cannot be undone, because the restore point leaves out folders that Git ignores',
  'it cannot be undone, because you chose to go on without a restore point',
  'it could change a Git repository inside the folder, and what Git then runs by itself cannot be undone',
  'it cannot be undone, because the restore point could not be saved',
] as const;

/** The reason as it may be shown: one of the list, or a general one for anything else. */
const shown = (detail: string | undefined): string => KERNEL_REASONS.find((reason) => reason === detail) ?? 'it is hard to undo';

/** The Decisor's reason for raising an ask. */
export function decisorSentence(level: RiskLevel | undefined): string {
  if (level === 'destructive') return 'Cortex asks first: this may be destructive or irreversible.';
  if (level === 'hard_to_undo') return 'Cortex asks first: this may be hard to undo.';
  return 'Cortex asks first: this may go beyond what you asked.';
}

/** An isolated command of the chat's folder (`Why::task`): one yes covers the next ones. */
export const TASK_SANDBOX = 'This runs isolated: only the chat’s folder can change, and there is no network. Allowing it lets the next isolated commands run without asking; you can take it back in Settings → Privacy & permissions.';

/** Work that nothing isolates (`Why::chat`): any yes covers the chat. */
export const WITHOUT_ISOLATION = 'Cortex cannot isolate its work here. If you allow it, it can change files and run commands on this computer in this chat. You can take it back in Settings → Privacy & permissions.';

/** A command here after the chat read something from outside: a yes lasts until it reads more. */
export const READ_SINCE =
  'After you let this chat work on this computer, it read content from outside, such as a web page or a message. Check that you expected this command. If you allow it, the next ones run without asking until the chat reads something from outside again.';

/** The next step on a website, or on the agent's machine, after the chat read something that is not from there. */
export const READ_ELSEWHERE =
  'You let this chat act here before. Since then it read content from somewhere else, such as another web page or a message. Check that you expected this step. If you allow it, the next ones here run without asking until the chat reads from somewhere else again.';

/** The next message, or step on a website, of a run that may do both by itself, after it read something from outside. */
export const READ_THEN_ACTS =
  'You let it send messages and act on websites by itself. Since then it read content from outside, such as a web page or a message. Check what this step sends, and where. If you allow it, the next ones run without asking until it reads something from outside again.';

/** A push whose address is not certain (`Why::pushes`, empty). */
export const UNCLEAR_PUSH = 'Cortex cannot tell where this command sends the work. Check the command.';

/** The sentence of a card that asks because of what the chat read after the person's yes (`Reason::ReadOutside`, `Reason::ReadElsewhere`, `Reason::ReadThenActs`). */
const readSince = (request: Pick<ApprovalRequest, 'reason'>): string | undefined =>
  ({
    'this chat has read content from outside since you let it work on this computer': READ_SINCE,
    'this chat has read content from somewhere else since you let it act there': READ_ELSEWHERE,
    'this chat has read content from outside since you let it send messages and act on websites by itself': READ_THEN_ACTS,
  })[request.reason?.detail ?? ''];

/** Whether the card asks once more because of what the chat read. */
export const askedAgain = (request: Pick<ApprovalRequest, 'reason'>): boolean => readSince(request) !== undefined;

/** What "Always allow" adds on a website's card: the sites, or every one the agent's machine may open. */
function websiteLine(request: Pick<ApprovalRequest, 'reason' | 'once_only' | 'sites'>): ReasonLine | null {
  if (request.once_only || request.reason?.detail !== 'it acts on a website') return null;
  const text = request.sites?.length
    ? `“Always allow” lets this chat click, type and send on ${request.sites.join(', ')} without asking again. You can take it back in Settings → Privacy & permissions.`
    : '“Always allow” lets this chat use websites from the agent’s machine without asking again. You can take it back in Settings → Privacy & permissions.';
  return { style: 'note', text };
}

/** What the chat read before the call, by where it came from (`cortex_tools::exposure`). */
export const READ_BEFORE = {
  web: 'This chat has read web pages, which other people write. Check that you expected this step.',
  mail: 'This chat has read mail, which other people write. Check that you expected this step.',
  service: 'This chat has read content from a connected service, which other people may write. Check that you expected this step.',
  several: 'This chat has read content from outside, such as a web page or a message. Check that you expected this step.',
  // Said only where nothing else asks: what the chat's own commands print is not content from outside.
  own: 'This chat has read what its commands printed, and this step can change files or send something. Check that you expected it.',
  connector: 'This chat can use a connection that you added by hand, and Cortex cannot check what it tells the assistant. Check that you expected this step.',
} as const;

/** What would be sent has characters that do not show (`cortex_tools::hidden_text`). */
export const HIDDEN_TEXT = 'What this step sends has characters that cannot be seen. Someone may have hidden something there.';

/** The line about what the chat has read, or none: `asks` when that is why the card is there. */
function readLine(read: { kind: string; sources: string[] }, asks: boolean): ReasonLine | null {
  if (read.kind === 'hidden_text') return { style: 'risk', text: HIDDEN_TEXT };
  const outside = (['web', 'mail', 'service'] as const).filter((from) => read.sources.includes(from));
  if (outside.length > 1) return { style: 'note', text: READ_BEFORE.several };
  if (outside[0]) return { style: 'note', text: READ_BEFORE[outside[0]] };
  if (!asks) return null;
  return { style: 'note', text: READ_BEFORE[read.sources.includes('connector') ? 'connector' : 'own'] };
}

/**
 * The card's lines, main reason first, then the others and what a yes would keep. A card of the
 * chat's approval mode also answers the untrusted-content gate, so it says when the chat has read
 * content from outside (`untrusted`); the gate's own card has what was read as its main reason.
 */
export function reasonLines(request: Pick<ApprovalRequest, 'reason' | 'untrusted' | 'also' | 'chat' | 'once_only' | 'sites' | 'pushes'>): ReasonLine[] {
  const lines: ReasonLine[] = [];
  const add = (line: ReasonLine | null) => line && lines.push(line);
  const reason = request.reason;
  const since = readSince(request);
  if (request.chat) lines.push({ style: 'risk', text: WITHOUT_ISOLATION });
  else if (since && !request.once_only) lines.push({ style: 'risk', text: since });
  else if (reason?.kind === 'risky') lines.push({ style: 'risk', text: `This asks even in the current mode: ${shown(reason.detail)}.` });
  else if (reason?.kind === 'decisor') lines.push({ style: 'risk', text: decisorSentence(reason.level) });
  else if (reason?.kind === 'task') lines.push({ style: 'note', text: TASK_SANDBOX });
  else if (reason) add(readLine(reason, true));
  for (const other of request.also ?? []) lines.push({ style: 'risk', text: `Also: ${shown(other)}.` });
  if (request.pushes?.length === 0) lines.push({ style: 'risk', text: UNCLEAR_PUSH });
  // Said already where it is the reason itself.
  if (request.untrusted && (!since || request.once_only)) add(readLine(request.untrusted, false));
  add(websiteLine(request));
  return lines;
}

/** What the local Code guard says of a call that it lets run (`tools/code_auto.rs`), beside reasons listed above. */
export const GUARD_REASON = 'this goes beyond what you asked';

/** Dynamic timeline notices from the local Code guard. */
export const codeDecisionNotices = (reason: string) => [`Allowed automatically: ${reason}`, `Blocked automatically: ${reason}`, 'No explicit risk detected'];
