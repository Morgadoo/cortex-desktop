/**
 * Chat totals are cumulative. A budget reserve is never a price. What a reply that broke off cost
 * is one, its model's, for tokens nobody reported: it counts, marked "≈".
 */
import type { UsageTotals } from '../core/api';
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

// Kernel section identifiers are stable English strings. Translate whole labels, including tool guidance.
export function contextLabel(label: string) {
  switch (label.replace(/^Prompt: /, '')) {
    case 'Tool definitions':
      return 'Tool definitions';
    case 'Instructions, knowledge, skills and tool definitions':
      return 'Instructions, knowledge, skills and tool definitions';
    case 'Your messages':
      return 'Your messages';
    case 'Answers':
      return 'Answers';
    case 'Tool results':
      return 'Tool results';
    case 'Tool calls':
      return 'Tool calls';
    case 'Thinking':
      return 'Thinking';
    case 'Images and files':
      return 'Images and files';
    case 'Summary of earlier messages':
      return 'Summary of earlier messages';
    case 'identity':
      return 'Assistant identity';
    case 'your instructions':
      return 'Your instructions';
    case 'project':
      return 'Project';
    case 'project decisions':
      return 'Project decisions';
    case 'project notebook':
      return 'Project notebook';
    case "project's other chats":
      return 'Other project chats';
    case 'code session':
      return 'Code chat';
    case 'code work':
      return 'Coding instructions';
    case 'unwatched run':
      return 'Unattended run';
    case 'folder names':
      return 'Names of files';
    case 'how to use tools':
      return 'Tool instructions';
    case 'memories':
      return 'Memories';
    case 'skills':
      return 'Skills';
    case 'canvases':
      return 'Canvases';
    case 'libraries':
      return 'Libraries';
    case 'app context':
      return 'App context';
    case 'interface language':
      return 'Interface language';
    case 'brief':
      return 'Instructions';
    case 'vault':
      return 'Vault';
    case 'chat instructions':
      return 'Chat instructions';
    case 'tools to load':
      return 'Available tools';
    case 'notebook':
      return 'Notebook';
    case 'organization':
      return 'Organization';
    case 'group':
      return 'Group';
    case 'team':
      return 'Team';
    case 'knowledge pages':
      return 'Knowledge pages';
    case 'plan mode':
      return 'Plan mode';
    default:
      return 'Other instructions';
  }
}

/** Said instead of a price nobody gives. */
export const COST_UNKNOWN = 'Cost unknown';

/** Without a baseline only the chat total is known. Never display a budget reserve as a price. */
export function replyCost(usage: UsageTotals, before?: UsageTotals) {
  const delta = before && usage.cost >= before.cost && usage.estimatedCost >= before.estimatedCost && usage.outputTokens > before.outputTokens;
  const total = chatUsage(delta ? { ...usage, cost: usage.cost - before.cost, estimatedCost: usage.estimatedCost - before.estimatedCost, brokenCost: usage.brokenCost - before.brokenCost } : usage);
  return { chatTotal: !delta, price: total.cost ?? COST_UNKNOWN };
}
