/** How a tool call reads in the transcript: its label, icon and the hint from its arguments. */
export const CONNECTOR_LABELS: Record<string, string> = {
  filesystem: 'Files',
  bash: 'Terminal',
  sandbox: 'Code',
  terminal: 'Terminal',
  browser: 'Web',
  email: 'Email',
  tool_results: 'Saved output',
  computer: 'Screen',
  machine: 'Agent machine',
};

export const CONNECTOR_ICONS: Record<string, string> = {
  filesystem: 'file',
  bash: 'terminal',
  sandbox: 'terminal',
  terminal: 'terminal',
  browser: 'globe',
  computer: 'monitor',
  // A domain the agent machine's proxy refused (R6.12).
  machine: 'globe',
};

/** Past-tense labels for the built-in tools, as a timeline reads them. */
const ACTIONS: Record<string, string> = {
  machine__allow_domain: 'Asked about a blocked domain',
  find_tools: 'Found tools',
  filesystem__fs_search: 'Searched files',
  filesystem__fs_read: 'Read a file',
  filesystem__fs_write: 'Wrote a file',
  filesystem__fs_edit: 'Edited a file',
  bash__run: 'Ran a command',
  browser__fetch: 'Fetched a page',
  browser__navigate: 'Browsed a page',
  tool_results__read: 'Read saved output',
  web_search: 'Searched the web',
  remember: 'Saved to knowledge',
  forget: 'Removed from knowledge',
  use_skill: 'Used a skill',
  video_evidence: 'Video analysis',
  update_plan: 'Updated the plan',
  show: 'Showed a widget',
  knowledge_write: 'Saved to knowledge',
  terminal_start: 'Started a background command',
  terminal_read: 'Read command output',
  terminal_stop: 'Stopped a command',
  knowledge_read: 'Read a knowledge page',
  knowledge_search: 'Searched knowledge',
  save_skill: 'Saved a skill',
  canvas: 'Wrote a canvas',
  delegate: 'Ran sub-agents',
  manage_agents: 'Managed agents',
  schedule_task: 'Created a routine',
  search_library: 'Searched your libraries',
  search_project: 'Searched the project',
  feeds_read: 'Read feeds',
  computer: 'Used the screen',
  computer__computer: 'Used the screen',
  run_code: 'Ran code',
  run_script: 'Ran a script',
  browser_view: 'Looked at a page',
  browser_act: 'Used a page',
  generate_image: 'Made an image',
  generate_video: 'Made a video',
  make_animation: 'Made an animation',
  read_document: 'Read a document',
  search_chats: 'Searched chats',
  read_chat: 'Read a chat',
  propose_decision: 'Proposed a decision',
  list_todos: 'Read the tasks',
  add_todo: 'Added a task',
  complete_todo: 'Completed a task',
  update_todo: 'Changed a task',
  propose_todos: 'Suggested tasks',
  delete_todo: 'Deleted a task',
  notify: 'Sent a notification',
  calendar_events: 'Read the calendar',
  find_contact: 'Looked up a contact',
  memory_search: 'Searched memory',
  recall: 'Searched memory',
  query_traces: 'Read run traces',
  get_run: 'Read a run',
  usage_stats: 'Read usage',
  failure_summary: 'Summarized failures',
  context_status: 'Checked the context',
  read_tool_output: 'Read saved output',
  unload_tools: 'Put tools away',
  create_tool: 'Made a tool',
  promote_tool: 'Kept a tool',
  retire_tool: 'Retired a tool',
  propose_change: 'Proposed a change',
  request_capability: 'Asked for a capability',
  fold_context: 'Summarized the earlier steps',
  message_agent: 'Wrote to another agent',
  update_notebook: 'Updated the agent’s notebook',
  notes_search: 'Searched your notes',
  notes_read: 'Read a note',
  notes_create: 'Created a note',
  notes_append: 'Added to a note',
  notes_patch: 'Changed a note',
  rules_check: 'Checked the project’s rules',
};

const BUILTIN_ICONS: Record<string, string> = {
  find_tools: 'tool',
  web_search: 'search',
  remember: 'book',
  forget: 'book',
  use_skill: 'skill',
  video_evidence: 'video',
  update_plan: 'check',
  show: 'chart',
  canvas: 'file',
  delegate: 'workflow',
  manage_agents: 'workflow',
  schedule_task: 'clock',
  search_library: 'library',
  search_project: 'folder',
  run_code: 'terminal',
  knowledge_write: 'book',
  terminal_start: 'terminal',
  terminal_read: 'terminal',
  terminal_stop: 'terminal',
  knowledge_read: 'book',
  knowledge_search: 'book',
  save_skill: 'skill',
  generate_image: 'sparkle',
  generate_video: 'video',
  make_animation: 'video',
  browser_view: 'globe',
  browser_act: 'globe',
  feeds_read: 'globe',
  computer: 'monitor',
  run_script: 'terminal',
  read_document: 'file',
  search_chats: 'chat',
  read_chat: 'chat',
  propose_decision: 'check',
  list_todos: 'checklist',
  add_todo: 'checklist',
  complete_todo: 'checklist',
  update_todo: 'checklist',
  propose_todos: 'checklist',
  delete_todo: 'trash',
  notify: 'info',
  calendar_events: 'calendar',
  find_contact: 'user',
  memory_search: 'book',
  recall: 'book',
  query_traces: 'list',
  get_run: 'list',
  usage_stats: 'list',
  failure_summary: 'list',
  context_status: 'context',
  read_tool_output: 'file',
  unload_tools: 'tool',
  create_tool: 'tool',
  promote_tool: 'tool',
  retire_tool: 'tool',
  propose_change: 'edit',
  request_capability: 'key',
  fold_context: 'context',
  message_agent: 'workflow',
  update_notebook: 'book',
  notes_search: 'book',
  notes_read: 'book',
  notes_create: 'book',
  notes_append: 'book',
  notes_patch: 'book',
  rules_check: 'check',
};

export function humanize(name: string): string {
  const words = name.replace(/[_-]+/g, ' ').trim();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

export function toolLabel(name: string): { connector: string; action: string; icon: string } {
  if (name === 'ask_user') return { connector: '', action: 'Asked you', icon: 'chat' };
  if (BUILTIN_ICONS[name]) return { connector: '', action: ACTIONS[name] ?? humanize(name), icon: BUILTIN_ICONS[name]! };
  const [connector = '', tool = name] = name.includes('__') ? name.split(/__(.*)/s) : ['', name];
  const label = CONNECTOR_LABELS[connector] ?? humanize(connector.replace(/^mcp-/, ''));
  const known = ACTIONS[name];
  return { connector: known ? '' : label, action: known ?? humanize(tool), icon: CONNECTOR_ICONS[connector] ?? 'tool' };
}

/**
 * The "Always allow" grants the app keeps for a chat, by plain name (change
 * `sandboxed-background`): the stored name is the tool's (`bash__run`), the one yes for the
 * isolated commands of the chat's folder (`task_commands`; `agent_task_commands` also answers an
 * agent that asks first), the isolated commands with a network (`network_commands`), or a
 * permission of `automatic-scope`: to work without isolation, on one website (`site:<host>`) or on
 * websites from an agent's machine (`machine:<agent>`).
 */
const GRANTS: Record<string, string> = {
  task_commands: 'Isolated commands in the chat’s folder',
  agent_task_commands: 'Isolated commands in the chat’s folder',
  network_commands: 'Isolated commands that can use the network',
  without_isolation: 'Edit files and run commands without isolation',
  site: 'Act on a website',
  machine: 'Act on websites from the agent’s machine',
  bash__run: 'Run commands',
  terminal__start: 'Start background commands',
  filesystem__fs_write: 'Write files',
  filesystem__fs_edit: 'Edit files',
  filesystem__fs_delete: 'Delete files',
  run_code: 'Run code',
  make_animation: 'Run the code of animations',
  run_script: 'Run scripts',
  terminal_start: 'Start background commands',
  terminal_stop: 'Stop background commands',
  browser_act: 'Use web pages',
  email__send: 'Send emails',
  schedule_task: 'Create routines',
  manage_agents: 'Change your agents',
  remember: 'Save to knowledge',
  knowledge_write: 'Save to knowledge',
};

/** A grant as Settings lists it: its plain name, and the connection it belongs to when it is not one of the app's own. */
export function grantLabel(name: string): { name: string; connection: string } {
  const known = GRANTS[name];
  if (known) return { name: known, connection: '' };
  // An agent's stored id says nothing to a person; the row names the chat.
  const [kind = '', what = ''] = name.split(/:(.*)/s);
  if (what && GRANTS[kind]) return { name: GRANTS[kind], connection: kind === 'site' ? what : '' };
  const [connector = '', tool = name] = name.includes('__') ? name.split(/__(.*)/s) : ['', name];
  return { name: humanize(tool), connection: connector ? (CONNECTOR_LABELS[connector] ?? humanize(connector.replace(/^mcp-/, ''))) : '' };
}

/** The argument worth showing next to a tool step: a path, a URL, a query or a command. */
export function argumentHint(args: Record<string, unknown>): string {
  for (const key of ['path', 'url', 'query', 'fact', 'command', 'script', 'pattern', 'question', 'name']) {
    const value = args[key];
    // A file is known by its name; the folder is in the step's details.
    if (key === 'path' && typeof value === 'string' && value) return value.split(/[\\/]/).filter(Boolean).pop() ?? value;
    if (typeof value === 'string' && value) return value;
    if (key === 'script' && value && typeof value === 'object') {
      const program = (value as { program?: unknown }).program;
      if (typeof program === 'string') return program;
    }
  }
  return '';
}

/**
 * What a call wants to do while its approval card waits: it has not run yet, so the past tense
 * ("Ran a command") would say it had (U2-05). Whole sentences, so each language words them.
 */
export const WANTS: Record<string, string> = {
  bash__run: 'Wants to run a command',
  filesystem__fs_write: 'Wants to write a file',
  filesystem__fs_edit: 'Wants to edit a file',
  filesystem__fs_delete: 'Wants to delete a file',
  run_code: 'Wants to run code',
  make_animation: 'Wants to run an animation’s code',
  run_script: 'Wants to run a script',
  terminal_start: 'Wants to start a background command',
  terminal_stop: 'Wants to stop a command',
  browser_act: 'Wants to use a page',
  email__send: 'Wants to send an email',
  schedule_task: 'Wants to create a routine',
  manage_agents: 'Wants to change your agents',
  remember: 'Wants to save to knowledge',
  knowledge_write: 'Wants to save to knowledge',
};

/**
 * What a call is while the model still writes it. Only the calls that carry a text worth waiting
 * for: a program, a page, a file (change `calm-long-runs`).
 */
const WRITES: Record<string, string> = {
  run_code: 'Writing code',
  run_script: 'Writing a script',
  create_tool: 'Writing a script',
  make_animation: 'Writing the animation',
  canvas: 'Writing',
  filesystem__fs_write: 'Writing a file',
  filesystem__fs_edit: 'Editing a file',
};

/** With fewer lines than this the call is written before the count can be read. */
const COUNTED_FROM = 5;

/** The words for a call being written, and whether to count its lines; null for the other calls. */
export function writingLabel(name: string, lines: number): { action: string; counted: boolean } | null {
  const action = WRITES[name];
  return action ? { action, counted: lines >= COUNTED_FROM } : null;
}

/** The label of a call that waits for approval: what it wants to do, or that it waits. */
export function wantsLabel(name: string): string {
  return WANTS[name] ?? 'Waiting for your approval';
}

/** The fields of a waiting approval that say which call it is for. */
interface Waiting {
  connector_id: string | null;
  tool_name: string;
  input: unknown;
}

/** JSON with sorted keys, so the same arguments compare equal whatever their order. */
function stable(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(stable).join(',')}]`;
  if (value && typeof value === 'object') {
    const entries = Object.entries(value as Record<string, unknown>).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
    return `{${entries.map(([k, v]) => `${JSON.stringify(k)}:${stable(v)}`).join(',')}}`;
  }
  return JSON.stringify(value) ?? 'null';
}

/** Whether `call` is the one an approval card in `approvals` waits on. */
export function awaitsApproval(call: { name: string; arguments: Record<string, unknown> }, approvals: readonly Waiting[]): boolean {
  const args = stable(call.arguments);
  return approvals.some((a) => {
    const names = [a.tool_name, `${a.connector_id ?? ''}__${a.tool_name}`, `${a.connector_id ?? ''}_${a.tool_name}`];
    return names.includes(call.name) && stable(a.input) === args;
  });
}
