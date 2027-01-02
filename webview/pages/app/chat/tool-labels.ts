/** How a tool call reads in the transcript: its label, icon and the hint from its arguments. */
import type { Part } from '../core/api';
import type { PluralForms } from '../core/plural';

/** How a run of the same tool reads, by count. */
export const RUN_LABELS: Record<string, PluralForms> = {
  browser__navigate: { one: 'Opened {0} web page', other: 'Opened {0} web pages' },
  browser__fetch: { one: 'Read {0} web page', other: 'Read {0} web pages' },
  web_search: { one: 'Searched the web · {0} query', other: 'Searched the web · {0} queries' },
  filesystem__fs_read: { one: 'Read {0} file', other: 'Read {0} files' },
  filesystem__fs_search: { one: 'Searched files · {0} search', other: 'Searched files · {0} searches' },
  filesystem__fs_write: { one: 'Wrote {0} file', other: 'Wrote {0} files' },
  filesystem__fs_edit: { one: 'Edited {0} file', other: 'Edited {0} files' },
  filesystem__fs_move: { one: 'Moved files', other: 'Moved files {0} times' },
  filesystem__fs_delete: { one: 'Deleted files', other: 'Deleted files {0} times' },
  bash__run: { one: 'Ran {0} command', other: 'Ran {0} commands' },
  canvas_read: { one: 'Read an artifact', other: 'Read an artifact {0} times' },
  canvas_try: { one: 'Tried the app', other: 'Tried the app {0} times' },
  remember: { one: 'Saved {0} fact to knowledge', other: 'Saved {0} facts to knowledge' },
};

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
  email: 'send',
  computer: 'monitor',
  // A domain the agent machine's proxy refused (R6.12).
  machine: 'globe',
};

/** What each of the app's own tools did, and what it is doing while it runs: a step never says it did what it has not done. */
const STEPS: Record<string, readonly [did: string, doing: string]> = {
  machine__allow_domain: ['Asked about a blocked site', 'Asking about a blocked site'],
  find_tools: ['Found tools', 'Looking for tools'],
  filesystem__fs_search: ['Searched files', 'Searching files'],
  filesystem__fs_read: ['Read a file', 'Reading a file'],
  filesystem__fs_write: ['Wrote a file', 'Writing a file'],
  filesystem__fs_edit: ['Edited a file', 'Editing a file'],
  filesystem__fs_move: ['Moved files', 'Moving files'],
  filesystem__fs_delete: ['Deleted files', 'Deleting files'],
  bash__run: ['Ran a command', 'Running a command'],
  browser__fetch: ['Read a web page', 'Reading a web page'],
  browser__navigate: ['Opened a web page', 'Opening a web page'],
  email__list_messages: ['Looked at your email', 'Looking at your email'],
  email__search_messages: ['Searched your email', 'Searching your email'],
  email__read_message: ['Read an email', 'Reading an email'],
  email__send_email: ['Sent an email', 'Sending an email'],
  tool_results__read: ['Read saved output', 'Reading saved output'],
  web_search: ['Searched the web', 'Searching the web'],
  remember: ['Saved to knowledge', 'Saving to knowledge'],
  forget: ['Removed from knowledge', 'Removing from knowledge'],
  use_skill: ['Used a skill', 'Using a skill'],
  video_evidence: ['Analyzed a video', 'Analyzing a video'],
  update_plan: ['Updated the plan', 'Updating the plan'],
  show: ['Showed a visual', 'Preparing a visual'],
  knowledge_write: ['Saved to knowledge', 'Saving to knowledge'],
  terminal_start: ['Started a command', 'Starting a command'],
  terminal_read: ['Checked a running command', 'Checking a running command'],
  terminal_stop: ['Stopped a command', 'Stopping a command'],
  knowledge_read: ['Read a knowledge page', 'Reading a knowledge page'],
  knowledge_search: ['Searched knowledge', 'Searching knowledge'],
  save_skill: ['Saved a skill', 'Saving a skill'],
  canvas: ['Made a document or an app', 'Making a document or an app'],
  canvas_read: ['Read an artifact', 'Reading an artifact'],
  canvas_try: ['Tried the app', 'Trying the app'],
  canvas_review: ['Checked the app against your request', 'Checking the app against your request'],
  answer_check: ['Checked the answer', 'Checking the answer'],
  delegate: ['Ran sub-agents', 'Running sub-agents'],
  manage_agents: ['Managed your agents', 'Managing your agents'],
  schedule_task: ['Created a routine', 'Creating a routine'],
  search_library: ['Searched your libraries', 'Searching your libraries'],
  search_project: ['Searched the project', 'Searching the project'],
  feeds_read: ['Read your news feeds', 'Reading your news feeds'],
  computer: ['Used the screen', 'Using the screen'],
  computer__computer: ['Used the screen', 'Using the screen'],
  run_code: ['Ran code', 'Running code'],
  run_script: ['Ran a script', 'Running a script'],
  browser_view: ['Looked at a page', 'Looking at a page'],
  browser_act: ['Used a page', 'Using a page'],
  generate_image: ['Made an image', 'Making an image'],
  generate_video: ['Made a video', 'Making a video'],
  make_animation: ['Made an animation', 'Making an animation'],
  read_document: ['Read a document', 'Reading a document'],
  search_chats: ['Searched your chats', 'Searching your chats'],
  read_chat: ['Read a chat', 'Reading a chat'],
  propose_decision: ['Proposed a decision', 'Proposing a decision'],
  list_todos: ['Read the tasks', 'Reading the tasks'],
  add_todo: ['Added a task', 'Adding a task'],
  complete_todo: ['Completed a task', 'Completing a task'],
  update_todo: ['Changed a task', 'Changing a task'],
  propose_todos: ['Suggested tasks', 'Suggesting tasks'],
  delete_todo: ['Deleted a task', 'Deleting a task'],
  notify: ['Sent a notification', 'Sending a notification'],
  calendar_events: ['Read the calendar', 'Reading the calendar'],
  find_contact: ['Looked up a contact', 'Looking up a contact'],
  memory_search: ['Searched memory', 'Searching memory'],
  recall: ['Searched memory', 'Searching memory'],
  query_traces: ['Looked at past runs', 'Looking at past runs'],
  get_run: ['Looked at a past run', 'Looking at a past run'],
  usage_stats: ['Checked your usage', 'Checking your usage'],
  failure_summary: ['Looked at what failed', 'Looking at what failed'],
  context_status: ['Checked the context', 'Checking the context'],
  read_tool_output: ['Read saved output', 'Reading saved output'],
  unload_tools: ['Put tools away', 'Putting tools away'],
  create_tool: ['Made a tool', 'Making a tool'],
  promote_tool: ['Kept a tool', 'Keeping a tool'],
  retire_tool: ['Retired a tool', 'Retiring a tool'],
  propose_change: ['Proposed a change', 'Proposing a change'],
  request_capability: ['Asked for a new permission', 'Asking for a new permission'],
  fold_context: ['Summarized the earlier steps', 'Summarizing the earlier steps'],
  message_agent: ['Wrote to another agent', 'Writing to another agent'],
  update_notebook: ['Updated the agent’s notebook', 'Updating the agent’s notebook'],
  notes_search: ['Searched your notes', 'Searching your notes'],
  notes_read: ['Read a note', 'Reading a note'],
  notes_create: ['Created a note', 'Creating a note'],
  notes_append: ['Added to a note', 'Adding to a note'],
  notes_patch: ['Changed a note', 'Changing a note'],
  rules_check: ['Checked the project’s rules', 'Checking the project’s rules'],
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
  canvas_read: 'file',
  canvas_try: 'play',
  canvas_review: 'check',
  answer_check: 'check',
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

/** A step's name, its connection when the tool is not the app's own, and its icon. `running` while its result is awaited. */
export function toolLabel(name: string, running = false): { connector: string; action: string; icon: string } {
  if (name === 'ask_user') return { connector: '', action: running ? 'Asking you' : 'Asked you', icon: 'chat' };
  const known = STEPS[name]?.[running ? 1 : 0];
  if (BUILTIN_ICONS[name]) return { connector: '', action: known ?? humanize(name), icon: BUILTIN_ICONS[name]! };
  const [connector = '', tool = name] = name.includes('__') ? name.split(/__(.*)/s) : ['', name];
  const label = CONNECTOR_LABELS[connector] ?? humanize(connector.replace(/^mcp-/, ''));
  return { connector: known ? '' : label, action: known ?? humanize(tool), icon: CONNECTOR_ICONS[connector] ?? 'tool' };
}

/**
 * The "Always allow" grants the app keeps for a chat, by plain name (change
 * `sandboxed-background`): the stored name is the tool's (`bash__run`), the one yes for the
 * isolated commands of the chat's folder (`task_commands`; `agent_task_commands` also answers an
 * agent that asks first), the isolated commands with a network (`network_commands`), or a
 * permission of `automatic-scope`: to work without isolation, on one website (`site:<host>`) or on
 * websites from an agent's machine (`machine:<agent>`), or to set an agent to work
 * (`message_agent:<agent>`).
 */
const GRANTS: Record<string, string> = {
  task_commands: 'Isolated commands in the chat’s folder',
  agent_task_commands: 'Isolated commands in the chat’s folder',
  network_commands: 'Isolated commands that can use the network',
  without_isolation: 'Edit files and run commands without isolation',
  change_folder: 'Change files in a folder',
  site: 'Act on a website',
  machine: 'Act on websites from the agent’s machine',
  bash__run: 'Run commands',
  terminal__start: 'Start commands',
  filesystem__fs_write: 'Write files',
  filesystem__fs_edit: 'Edit files',
  filesystem__fs_move: 'Move files',
  filesystem__fs_delete: 'Delete files',
  run_code: 'Run code',
  isolated_code: 'Run code',
  online_code: 'Run code',
  make_animation: 'Run the code of animations',
  run_script: 'Run scripts',
  terminal_start: 'Start commands',
  terminal_stop: 'Stop background commands',
  browser_act: 'Use web pages',
  email__send_email: 'Send emails',
  schedule_task: 'Create routines',
  manage_agents: 'Change your agents',
  message_agent: 'Set another agent to work',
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
  filesystem__fs_move: 'Wants to move files',
  filesystem__fs_delete: 'Wants to delete files',
  run_code: 'Wants to run code',
  make_animation: 'Wants to run an animation’s code',
  run_script: 'Wants to run a script',
  terminal_start: 'Wants to run a command',
  terminal_stop: 'Wants to stop a command',
  browser_act: 'Wants to use a page',
  email__send_email: 'Wants to send an email',
  schedule_task: 'Wants to create a routine',
  manage_agents: 'Wants to change your agents',
  message_agent: 'Wants to set another agent to work',
  remember: 'Wants to save to knowledge',
  knowledge_write: 'Wants to save to knowledge',
};

/**
 * What a call is while the model still writes it: the calls that carry a text worth waiting for (a
 * program, a page, a file; change `calm-long-runs`), and those that may ask before they run.
 */
const WRITES: Record<string, string> = {
  run_code: 'Writing code',
  run_script: 'Writing a script',
  create_tool: 'Writing a script',
  make_animation: 'Writing the animation',
  canvas: 'Writing',
  filesystem__fs_write: 'Writing a file',
  filesystem__fs_edit: 'Editing a file',
  bash__run: 'Preparing a command',
  terminal_start: 'Preparing a command',
  email__send_email: 'Writing an email',
  schedule_task: 'Preparing a routine',
};

/** With fewer lines than this the call is written before the count can be read. */
const COUNTED_FROM = 5;

/** What the line under the reply says while a call is written, its connection apart, and whether to count its lines. */
export function pendingLabel(name: string, lines: number): { connector: string; action: string; counted: boolean } {
  const writing = WRITES[name];
  if (writing) return { connector: '', action: writing, counted: lines >= COUNTED_FROM };
  // Nothing ran yet, and a call that asks first may never run.
  const { connector, action } = WANTS[name] ? { connector: '', action: WANTS[name] } : toolLabel(name, true);
  return { connector, action, counted: false };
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

/**
 * How a run of the same tool reads when every call in it failed: a failed edit never reads as
 * "Edited a file" (change `dogfood-fixes-1`). Other tools keep their label and the red count.
 */
export const FAILED_RUN_LABELS: Record<string, PluralForms> = {
  filesystem__fs_edit: { one: 'Edit failed', other: '{0} edits failed' },
  filesystem__fs_write: { one: 'Could not write the file', other: 'Could not write {0} files' },
  canvas: { one: 'Tried to save an artifact', other: 'Tried to save an artifact {0} times' },
  web_search: { one: 'The web search did not work', other: '{0} web searches did not work' },
};

/** The icon of a step on a line of its own. */
export function iconOf(part: Part): string {
  return part.kind === 'tool' ? toolLabel(part.name).icon : 'checkCircle';
}

/** Whether `part` is a question to the person that still waits: its card has the words, so the step only names it. */
export function asksNow(part: Part | undefined): boolean {
  return part?.kind === 'tool' && part.name === 'ask_user' && part.output === null;
}

/** Whether `call` is the one an approval card in `approvals` waits on. */
export function awaitsApproval(call: { name: string; arguments: Record<string, unknown> }, approvals: readonly Waiting[]): boolean {
  const args = stable(call.arguments);
  return approvals.some((a) => {
    const names = [a.tool_name, `${a.connector_id ?? ''}__${a.tool_name}`, `${a.connector_id ?? ''}_${a.tool_name}`];
    return names.includes(call.name) && stable(a.input) === args;
  });
}
