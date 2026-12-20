/** Chat totals are cumulative. A budget reserve is never a price. */
import type { UsageTotals } from '../core/api';

export function chatUsage(usage: UsageTotals) {
  const tokens = usage.inputTokens + usage.outputTokens;
  const unknown = usage.estimatedCost > 0;
  const cost = !unknown && usage.cost > 0 ? `$${usage.cost.toFixed(usage.cost < 0.01 ? 4 : 2)}` : null;
  return { tokens, unknown, cost, label: `${tokens.toLocaleString()} tokens` };
}

// Kernel section identifiers are stable English strings. Translate whole labels, including tool guidance.
const sections: Record<string, string> = {
  'Tool definitions': 'Tool definitions',
  'Instructions, knowledge, skills and tool definitions': 'Instructions, knowledge, skills and tool definitions',
  'Your messages': 'Your messages',
  Answers: 'Answers',
  'Tool results': 'Tool results',
  'Tool calls': 'Tool calls',
  Thinking: 'Thinking',
  'Images and files': 'Images and files',
  'Summary of earlier messages': 'Summary of earlier messages',
  identity: 'Assistant identity',
  'your instructions': 'Your instructions',
  project: 'Project',
  'project decisions': 'Project decisions',
  'project notebook': 'Project notebook',
  "project's other chats": 'Other project chats',
  'code session': 'Code session',
  'code work': 'Coding instructions',
  'unwatched run': 'Unattended run',
  'how to use tools': 'Tool instructions',
  memories: 'Memories',
  skills: 'Skills',
  canvases: 'Canvases',
  libraries: 'Libraries',
  'app context': 'App context',
  'interface language': 'Interface language',
  brief: 'Instructions',
  vault: 'Vault',
  'chat instructions': 'Chat instructions',
  'tools to load': 'Available tools',
  notebook: 'Notebook',
  organization: 'Organization',
  group: 'Group',
  team: 'Team',
  'knowledge pages': 'Knowledge pages',
  'plan mode': 'Plan mode',
};

export function contextLabel(label: string) {
  return sections[label.replace(/^Prompt: /, '')] ?? 'Other instructions';
}
