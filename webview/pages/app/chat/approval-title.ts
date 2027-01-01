/**
 * The question an approval card asks: who wants to act (the assistant, or an agent by name) and
 * what it would do, in words. Each is a whole sentence with the agent's name in its slot, so
 * every language can order and agree it ("Permitir que o agente {0} clique…"); a tool from a
 * Ligação keeps its own name. No window needed, so it is tested on its own.
 */
import { plural } from '../core/plural';
import type { ApprovalRequest } from '../core/api';
import { TOOL_CHOICES } from '../pages/agent-tool-choices';
import { argumentHint, CONNECTOR_LABELS, humanize } from './tool-labels';

/** Preserve every field for review, including the structure of arrays and nested arguments. */
export function approvalFields(input: unknown, path = ''): [string, string][] {
  if (input && typeof input === 'object') {
    return Object.entries(input).flatMap(([key, value]) => {
      const label = Array.isArray(input) ? String(Number(key) + 1) : humanize(key);
      return approvalFields(value, path ? `${path} › ${label}` : label);
    });
  }
  return [[path, String(input ?? '—')]];
}

export function approvalTarget(input: unknown): string {
  if (!input || typeof input !== 'object') return '';
  const args = input as Record<string, unknown>;
  // Who receives a message says more about it than its subject.
  const to = [args.to].flat().filter((v) => typeof v === 'string');
  const text = (argumentHint(args) || to.join(', ') || [args.title, args.target, args.subject, args.domain, args.recipient, args.action].find((v): v is string => typeof v === 'string') || '').replace(/\s+/g, ' ').trim();
  return text.length > 100 ? `${text.slice(0, 100)}…` : text;
}

/** The files a call of the file tool moves or deletes: the first ones, and how many more. */
export function namedFiles(input: unknown): { shown: string[]; more: number } | null {
  const { paths, moves } = (input ?? {}) as { paths?: unknown; moves?: unknown };
  const names = Array.isArray(moves) ? moves.map((move: { from?: unknown; to?: unknown } | null) => `${String(move?.from ?? '—')} → ${String(move?.to ?? '—')}`) : Array.isArray(paths) ? paths.map(String) : [];
  return names.length ? { shown: names.slice(0, 5), more: Math.max(0, names.length - 5) } : null;
}

/** Limit both the line count and minified single-line scripts. */
export function codePreview(code: string): string {
  const start = code.split('\n', 3).join('\n').slice(0, 240);
  return start === code ? code : `${start}…`;
}

/** The agent a chat runs as, when it does: its name, and whether it has a machine (R6.3). */
export interface Asker {
  name: string;
  machine: boolean;
}

/** Who acts: the agent the request names, which can work for the chat's own, else the chat's. */
export function askerOf(request: Pick<ApprovalRequest, 'agent'>, chatAgent: string | undefined, agents: { id: string; name: string; machine?: unknown }[]): Asker | null {
  const agent = agents.find((a) => (request.agent ? a.name === request.agent : a.id === chatAgent));
  if (agent) return { name: agent.name, machine: Boolean(agent.machine) };
  return request.agent ? { name: request.agent, machine: false } : null;
}

/** One request in the assistant's words and in an agent's. */
interface Ask {
  assistant: string;
  agent: (name: string) => string;
}

/** The built-in calls that ask, by `connector__tool` (or the tool's name alone). */
const ASKS: Record<string, Ask> = {
  filesystem__fs_write: { assistant: 'Allow the assistant to write a file?', agent: (n) => `Allow the agent ${n} to write a file?` },
  filesystem__fs_edit: { assistant: 'Allow the assistant to edit a file?', agent: (n) => `Allow the agent ${n} to edit a file?` },
  filesystem__fs_move: { assistant: 'Allow the assistant to move files?', agent: (n) => `Allow the agent ${n} to move files?` },
  filesystem__fs_delete: { assistant: 'Allow the assistant to delete files?', agent: (n) => `Allow the agent ${n} to delete files?` },
  bash__run: { assistant: 'Allow the assistant to run a command?', agent: (n) => `Allow the agent ${n} to run a command?` },
  sandbox__run_code: { assistant: 'Allow the assistant to run this code?', agent: (n) => `Allow the agent ${n} to run this code?` },
  sandbox__make_animation: { assistant: 'Allow the assistant to run this animation’s code?', agent: (n) => `Allow the agent ${n} to run this animation’s code?` },
  terminal__start: { assistant: 'Allow the assistant to run a command?', agent: (n) => `Allow the agent ${n} to run a command?` },
  browser__fetch: { assistant: 'Allow the assistant to send a web request?', agent: (n) => `Allow the agent ${n} to send a web request?` },
  browser__browser_act: { assistant: 'Allow the assistant to use this website?', agent: (n) => `Allow the agent ${n} to use this website?` },
  browser__navigate: { assistant: 'Allow the assistant to open a page?', agent: (n) => `Allow the agent ${n} to open a page?` },
  schedule_task: { assistant: 'Allow the assistant to create a routine?', agent: (n) => `Allow the agent ${n} to create a routine?` },
  delete_todo: { assistant: 'Allow the assistant to delete a task from your list?', agent: (n) => `Allow the agent ${n} to delete a task from your list?` },
  save_skill: { assistant: 'Allow the assistant to save a skill?', agent: (n) => `Allow the agent ${n} to save a skill?` },
  filesystem__fs_read: { assistant: 'Allow the assistant to read a file?', agent: (n) => `Allow the agent ${n} to read a file?` },
  filesystem__fs_search: { assistant: 'Allow the assistant to search files?', agent: (n) => `Allow the agent ${n} to search files?` },
  email__search_messages: { assistant: 'Allow the assistant to search your email?', agent: (n) => `Allow the agent ${n} to search your email?` },
  email__read_message: { assistant: 'Allow the assistant to read an email?', agent: (n) => `Allow the agent ${n} to read an email?` },
  feeds__feeds_read: { assistant: 'Allow the assistant to read your news feeds?', agent: (n) => `Allow the agent ${n} to read your news feeds?` },
  video_evidence: { assistant: 'Allow the assistant to analyze a video?', agent: (n) => `Allow the agent ${n} to analyze a video?` },
  notes_create: { assistant: 'Allow the assistant to create a note?', agent: (n) => `Allow the agent ${n} to create a note?` },
  notes_append: { assistant: 'Allow the assistant to add to a note?', agent: (n) => `Allow the agent ${n} to add to a note?` },
  notes_patch: { assistant: 'Allow the assistant to change a note?', agent: (n) => `Allow the agent ${n} to change a note?` },
  create_tool: { assistant: 'Allow the assistant to change a tool you approved?', agent: (n) => `Allow the agent ${n} to change a tool you approved?` },
  promote_tool: { assistant: 'Allow the assistant to keep this tool for all your chats?', agent: (n) => `Allow the agent ${n} to keep this tool for all your chats?` },
  retire_tool: { assistant: 'Allow the assistant to retire a tool?', agent: (n) => `Allow the agent ${n} to retire a tool?` },
  request_capability: { assistant: 'Allow the assistant to give a tool more access?', agent: (n) => `Allow the agent ${n} to give a tool more access?` },
  manage_agents: { assistant: 'Allow the assistant to change your agents?', agent: (n) => `Allow the agent ${n} to change your agents?` },
  message_agent: { assistant: 'Allow the assistant to write to another agent?', agent: (n) => `Allow the agent ${n} to write to another agent?` },
  propose_change: { assistant: 'Allow the assistant to change how it works?', agent: (n) => `Allow the agent ${n} to change how it works?` },
};

/** What a `computer` call does, by its `action`. */
type ScreenAct = 'click' | 'type' | 'start' | 'use';

function screenAct(input: unknown): ScreenAct {
  const action = (input as { action?: unknown } | null)?.action;
  if (action === 'click' || action === 'double_click' || action === 'right_click') return 'click';
  if (action === 'type' || action === 'key') return 'type';
  if (action === 'start_machine') return 'start';
  return 'use';
}

/** A `computer` call: on the person's screen, or inside the agent's machine. */
function screenTitle(act: ScreenAct, asker: Asker | null): string {
  if (asker?.machine) {
    const n = asker.name;
    if (act === 'click') return `Allow the agent ${n} to click on its machine's screen?`;
    if (act === 'type') return `Allow the agent ${n} to type on its machine?`;
    if (act === 'start') return `Allow the agent ${n} to start its machine?`;
    return `Allow the agent ${n} to use its machine's screen?`;
  }
  if (asker) {
    const n = asker.name;
    if (act === 'click') return `Allow the agent ${n} to click on your screen?`;
    if (act === 'type') return `Allow the agent ${n} to type on your computer?`;
    return `Allow the agent ${n} to use your screen?`;
  }
  if (act === 'click') return 'Allow the assistant to click on your screen?';
  if (act === 'type') return 'Allow the assistant to type on your computer?';
  return 'Allow the assistant to use your screen?';
}

/** The folder a chat asks to change, and whether what its commands do there can be undone. */
export function changeFolder(request: Pick<ApprovalRequest, 'tool_name' | 'input'>): { path: string; name: string; undoesCommands: boolean } | null {
  const input = (request.input ?? {}) as { changeFolder?: unknown; undoesCommands?: unknown };
  if (request.tool_name !== 'request_capability' || typeof input.changeFolder !== 'string') return null;
  const path = input.changeFolder;
  return { path, name: path.split(/[\\/]/).filter(Boolean).pop() ?? path, undoesCommands: input.undoesCommands === true };
}

/** The card's question for `request`, asked by `asker` (null: the assistant itself). */
export function approvalTitle(request: Pick<ApprovalRequest, 'connector_id' | 'tool_name' | 'input'>, asker: Asker | null): string {
  const folder = changeFolder(request);
  if (folder) return asker ? `Allow the agent ${asker.name} to change files in ${folder.name}?` : `Allow this chat to change files in ${folder.name}?`;
  if (request.connector_id === 'computer') return screenTitle(screenAct(request.input), asker);
  // An agent machine's proxy refused a domain (R6.12): who tried, and where.
  if (request.connector_id === 'machine' && request.tool_name === 'allow_domain') {
    const domains = domainsOf(request.input);
    if (domains.length > 1) {
      // Change `agent-computer-ux`: the sites one page pulled in, on one card.
      return asker
        ? plural(domains.length, { one: 'The agent {1} tried to reach a site', other: 'The agent {1} tried to reach {0} sites' }, asker.name)
        : plural(domains.length, { one: 'The agent tried to reach a site', other: 'The agent tried to reach {0} sites' });
    }
    const domain = domains[0] ?? '';
    return asker ? `The agent ${asker.name} tried to reach ${domain}` : `The agent tried to reach ${domain}`;
  }
  if (!request.connector_id && request.tool_name === 'message_agent') {
    const other = (request.input as { agent?: unknown } | null)?.agent;
    const name = typeof other === 'string' ? other.trim() : '';
    return asker ? `Allow the agent ${asker.name} to set the agent ${name} to work?` : `Allow the assistant to set the agent ${name} to work?`;
  }
  const fullName = request.connector_id ? `${request.connector_id}__${request.tool_name}` : request.tool_name;
  if (fullName === 'email__send_email') {
    const args = (request.input ?? {}) as Record<string, unknown>;
    const count = ['to', 'cc', 'bcc'].flatMap((key) => args[key] ?? []).filter((v) => typeof v === 'string' && v.trim()).length;
    if (count)
      return asker ? plural(count, { one: 'Allow {1} to send email to one person?', other: 'Allow {1} to send email to {0} people?' }, asker.name) : plural(count, { one: 'Send email to one person?', other: 'Send email to {0} people?' });
  }
  const known = ASKS[fullName];
  if (known) return asker ? known.agent(asker.name) : known.assistant;
  // A Ligação's tool keeps its own name; the Ligação is named after it.
  const own = request.connector_id ? undefined : TOOL_CHOICES.find((t) => t.id === request.tool_name);
  const tool = own?.label ?? humanize(request.tool_name);
  if (request.connector_id === 'script') return asker ? `Allow the agent ${asker.name} to use ${tool}, one of your tools?` : `Allow the assistant to use ${tool}, one of your tools?`;
  const connector = request.connector_id ? (CONNECTOR_LABELS[request.connector_id] ?? humanize(request.connector_id.replace(/^mcp-/, ''))) : '';
  if (connector) return asker ? `Allow the agent ${asker.name} to use ${tool} from ${connector}?` : `Allow the assistant to use ${tool} from ${connector}?`;
  return asker ? `Allow the agent ${asker.name} to use ${tool}?` : `Allow the assistant to use ${tool}?`;
}

/** The domains a machine's domain card asks about: every one when several, else its one. */
export function domainsOf(input: unknown): string[] {
  const value = (input ?? {}) as { domain?: unknown; domains?: unknown };
  if (Array.isArray(value.domains)) return value.domains.map(String).filter(Boolean);
  return typeof value.domain === 'string' && value.domain ? [value.domain] : [];
}
