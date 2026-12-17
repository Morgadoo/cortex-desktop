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

/** The Decisor's reason for raising an ask. */
export function decisorSentence(level: RiskLevel | undefined): string {
  if (level === 'destructive') return 'The Decisor asks first: this may be destructive or irreversible.';
  if (level === 'hard_to_undo') return 'The Decisor asks first: this may be hard to undo.';
  return 'The Decisor asks first: this may go beyond what you asked.';
}

function untrustedLine(sources: string[]): ReasonLine {
  return { style: 'note', text: `This conversation has read content from ${sources.join(', ') || 'an untrusted source'}, so the call needs your approval.` };
}

/**
 * The card's lines, main reason first. A card of the chat's approval mode also answers the
 * untrusted-content gate, so it says when the conversation read untrusted content (`untrusted`);
 * the gate's own card has that as its main reason.
 */
export function reasonLines(request: Pick<ApprovalRequest, 'reason' | 'untrusted'>): ReasonLine[] {
  const lines: ReasonLine[] = [];
  const reason = request.reason;
  if (reason?.kind === 'auto') lines.push({ style: 'auto', text: `Auto checked this and wants your OK: ${reason.detail ?? 'it goes beyond what you asked'}.` });
  else if (reason?.kind === 'risky') lines.push({ style: 'risk', text: `This asks even in the current mode: ${reason.detail ?? 'it is hard to undo'}.` });
  else if (reason?.kind === 'decisor') lines.push({ style: 'risk', text: decisorSentence(reason.level) });
  else if (reason) lines.push(untrustedLine(reason.sources));
  if (request.untrusted) lines.push(untrustedLine(request.untrusted.sources));
  return lines;
}
