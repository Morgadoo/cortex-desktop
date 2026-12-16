/**
 * A project's decision log as the Decisions tab and the transcript read it (roadmap R4.4, design
 * D6–D7 of `decision-log`): the groups the tab shows, who decided each, what replaced it, and the
 * `[decision: <id>]` citation an answer carries. No DOM here, so it is unit-tested.
 */
import type { Decision } from './api';

/** A decision citation in an answer: `[decision: d1a2b3c]` (the space is optional). */
export const DECISION_CITE = /\[decision:\s?(d[0-9a-f]{7})\]/g;

/** What the tab shows, in its order: proposals to review, decisions in force, earlier ones. */
export interface DecisionGroups {
  /** Proposals by Cortex waiting for the person, oldest first. */
  proposed: Decision[];
  /** In force, newest first. */
  active: Decision[];
  /** Superseded and withdrawn, most recently changed first. Declined proposals are not shown. */
  earlier: Decision[];
}

const time = (at: string) => Date.parse(at) || 0;

export function groups(decisions: readonly Decision[]): DecisionGroups {
  const of = (...status: Decision['status'][]) => decisions.filter((d) => status.includes(d.status));
  return {
    proposed: of('proposed').sort((a, b) => time(a.changedAt) - time(b.changedAt)),
    active: of('active').sort((a, b) => time(b.decidedAt) - time(a.decidedAt)),
    earlier: of('superseded', 'withdrawn').sort((a, b) => time(b.changedAt) - time(a.changedAt)),
  };
}

/** How many decisions are in force: the tab's count. */
export function activeCount(decisions: readonly Decision[]): number {
  return decisions.filter((d) => d.status === 'active').length;
}

/** Who decided, as the tab says it. */
export function byline(d: Decision): string {
  if (d.by.kind === 'person') return 'Decided by you';
  return d.status === 'proposed' ? 'Suggested by Cortex' : 'Suggested by Cortex, accepted by you';
}

/** The decision that replaced `d`, when it was superseded and the newer one is in the log. */
export function replacement(d: Decision, all: readonly Decision[]): Decision | undefined {
  return d.supersededBy ? all.find((o) => o.id === d.supersededBy) : undefined;
}

/** The decision ids an answer cites, each once, in order. */
export function citedDecisions(text: string): string[] {
  const ids: string[] = [];
  for (const m of text.matchAll(DECISION_CITE)) if (!ids.includes(m[1]!)) ids.push(m[1]!);
  return ids;
}

/** The first sentence of an answer, on one line: what "Mark as decision" suggests. */
export function firstSentence(text: string, max = 200): string {
  const line = text
    .replace(/[#*_`>]+/g, ' ')
    .replace(/\[[^\]]*\]/g, ' ')
    .split(/\s+/)
    .filter(Boolean)
    .join(' ');
  const end = line.search(/[.!?](\s|$)/);
  const sentence = end >= 0 ? line.slice(0, end + 1) : line;
  return sentence.length > max ? `${sentence.slice(0, max - 1).trim()}…` : sentence;
}
