/**
 * Chat totals are cumulative. A budget reserve is never a price. What a reply that broke off cost
 * is one, its model's, for tokens nobody reported: it counts, marked "≈".
 */
import type { UsageTotals } from '../core/api';
import type { ContextBreakdown, Slice } from '../core/generated/ipc';
import { formatNumber, money } from '../core/locale';

export function chatUsage(usage: UsageTotals) {
  const tokens = usage.inputTokens + usage.outputTokens;
  // The two are summed apart, so they can differ by a rounding error.
  const unknown = usage.estimatedCost - usage.brokenCost > 1e-9;
  const broken = usage.brokenCost > 0;
  const total = usage.cost + usage.brokenCost;
  const cost = !unknown && total > 0 ? `${broken ? '≈ ' : ''}${money(total)}` : null;
  return { tokens, unknown, broken, cost, label: `${formatNumber(tokens)} tokens` };
}

/** The groups of what a message carries, in the order of their colours. */
const GROUPS = {
  you: 'Your messages',
  replies: 'Replies',
  steps: 'What Cortex looked up and did',
  knows: 'Files, projects and memories',
  summary: 'Summary of earlier messages',
  setup: 'What Cortex needs to work',
};
type Group = keyof typeof GROUPS;

/** The engine's stored name of each part, joined with hyphens: its group, and its name in everyday words. */
const PARTS = new Map<string, [Group, string]>(
  Object.entries({
    'your-messages': ['you', GROUPS.you],
    'answers': ['replies', GROUPS.replies],
    'thinking': ['replies', 'Thinking'],
    'tool-results': ['steps', 'Results of searches, files and commands'],
    'tool-calls': ['steps', 'Searches, files and commands it asked for'],
    'images-and-files': ['knows', 'Images and files'],
    'project': ['knows', 'Project'],
    'project-decisions': ['knows', 'Project decisions'],
    'project-notebook': ['knows', 'Project notebook'],
    'project-glossary': ['knows', 'Project glossary'],
    "project's-other-chats": ['knows', 'Other project chats'],
    'memories': ['knows', 'Memories'],
    'related-facts': ['knows', 'Memories that fit this message'],
    'libraries': ['knows', 'Libraries'],
    'knowledge-pages': ['knows', 'Knowledge pages'],
    'canvases': ['knows', 'Canvases'],
    'notebook': ['knows', 'Notebook'],
    'summary-of-earlier-messages': ['summary', GROUPS.summary],
    'tool-definitions': ['setup', 'Descriptions of its tools'],
    'how-to-use-tools': ['setup', 'Rules for using its tools'],
    'tools-to-load': ['setup', 'List of tools it can add when needed'],
    'instructions,-knowledge,-skills-and-tool-definitions': ['setup', 'Instructions, knowledge, skills and tools'],
    'identity': ['setup', 'Who Cortex is and how it answers'],
    'your-instructions': ['setup', 'Your instructions'],
    'chat-instructions': ['setup', 'Instructions for this chat'],
    'brief': ['setup', 'Instructions'],
    'skills': ['setup', 'Skills'],
    'app-context': ['setup', 'About Cortex and this computer'],
    'interface-language': ['setup', 'Interface language'],
    'code-session': ['setup', 'The folder it works in'],
    'code-work': ['setup', 'Coding instructions'],
    'plan-mode': ['setup', 'Plan mode'],
    'unwatched-run': ['setup', 'Rules for working with nobody watching'],
    'routine': ['setup', 'Rules for a routine'],
    'vault': ['setup', 'Vault'],
    'organization': ['setup', 'Agents it manages'],
    'group': ['setup', 'Agents it can ask'],
    'team': ['setup', 'Agents it can ask'],
  })
);

/** What a message carries, in groups, the largest first. They add up to `used`: the parts are estimates, and are fitted to what was measured. */
export function contextGroups(slices: Slice[], used: number) {
  const scale = used / (slices.reduce((n, s) => n + s.tokens, 0) || 1);
  const groups = new Map<Group, { label: string; tone: number; tokens: number; parts: { label: string; name: string; tokens: number }[] }>();
  let counted = 0;
  let given = 0;
  for (const slice of slices) {
    counted += slice.tokens;
    const tokens = Math.round(counted * scale) - given;
    given += tokens;
    const name = slice.label.replace(/^Prompt: /, '');
    // A part that a later engine adds is something Cortex sends by itself.
    const [id, label] = PARTS.get(name.toLowerCase().replace(/ /g, '-')) ?? (['setup', 'Other instructions'] as const);
    const group = groups.get(id) ?? { label: GROUPS[id], tone: Object.keys(GROUPS).indexOf(id) + 1, tokens: 0, parts: [] };
    group.tokens += tokens;
    group.parts.push({ label, name, tokens });
    groups.set(id, group);
  }
  const largestFirst = (a: { tokens: number }, b: { tokens: number }) => b.tokens - a.tokens;
  for (const group of groups.values()) group.parts.sort(largestFirst);
  return [...groups.values()].sort(largestFirst);
}

/** How full a chat is, and what happens next. `used` is an estimate until a reply was measured. */
export function fullness(view: ContextBreakdown) {
  const used = view.measured || view.slices.reduce((n, s) => n + s.tokens, 0);
  const share = view.window ? Math.min(1, used / view.window) : 0;
  return { used, share, estimated: !view.measured, next: view.summaryNext ? 'summary' : view.summarizesPast === null && share > 0.6 ? 'stuck' : 'room' } as const;
}

/** Said instead of a price nobody gives. */
export const COST_UNKNOWN = 'Cost unknown';

/** Without a baseline only the chat total is known. Never display a budget reserve as a price. */
export function replyCost(usage: UsageTotals, before?: UsageTotals) {
  const delta = before && usage.cost >= before.cost && usage.estimatedCost >= before.estimatedCost && usage.outputTokens > before.outputTokens;
  const total = chatUsage(delta ? { ...usage, cost: usage.cost - before.cost, estimatedCost: usage.estimatedCost - before.estimatedCost, brokenCost: usage.brokenCost - before.brokenCost } : usage);
  return { chatTotal: !delta, price: total.cost ?? COST_UNKNOWN };
}
