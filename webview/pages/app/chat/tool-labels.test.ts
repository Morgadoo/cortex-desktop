import assert from 'node:assert/strict';
import test from 'node:test';
import { readdirSync, readFileSync } from 'node:fs';
import { argumentHint, asksNow, awaitsApproval, grantLabel, humanize, pendingLabel, toolLabel, WANTS, wantsLabel } from './tool-labels';
import type { Part } from '../core/api';
import catalog from '../../../../src-tauri/i18n/catalog.json';

test('a question waits until it has its answer', () => {
  const ask = (name: string, output: string | null) => ({ kind: 'tool', callId: 'a', name, arguments: {}, output, isError: false }) as Part;
  assert.equal(asksNow(ask('ask_user', null)), true);
  assert.equal(asksNow(ask('ask_user', 'By email')), false);
  assert.equal(asksNow(ask('web_search', null)), false);
  assert.equal(asksNow(undefined), false);
});

test('tool names read as words', () => {
  assert.equal(humanize('read_file'), 'Read file');
  assert.equal(humanize(''), '');
});

test('built-in, known and connector tools get their labels', () => {
  assert.deepEqual(toolLabel('ask_user'), { connector: '', action: 'Asked you', icon: 'chat' });
  const mcp = toolLabel('mcp-github__list_issues');
  assert.equal(mcp.connector, 'Github');
  assert.equal(mcp.action, 'List issues');
  assert.equal(mcp.icon, 'tool');
  const files = toolLabel('filesystem__frobnicate');
  assert.equal(files.connector, 'Files');
  assert.equal(files.action, 'Frobnicate');
});

test('the hint is the first telling argument; a path shows its file name', () => {
  assert.equal(argumentHint({ path: '/home/me/notes/today.md', query: 'x' }), 'today.md');
  assert.equal(argumentHint({ query: 'weather' }), 'weather');
  assert.equal(argumentHint({ script: { program: 'print(1)' } }), 'print(1)');
  assert.equal(argumentHint({ other: 'x' }), '');
});

test('built-in tools read as words, never as their raw names', () => {
  assert.deepEqual(toolLabel('computer'), { connector: '', action: 'Used the screen', icon: 'monitor' });
  assert.equal(toolLabel('computer__computer').action, 'Used the screen');
  assert.equal(toolLabel('computer__computer').connector, '');
  assert.equal(toolLabel('read_document').action, 'Read a document');
  assert.equal(toolLabel('run_code').action, 'Ran code');
  // A Ligação's tool keeps its own name.
  assert.equal(toolLabel('mcp-notion__search_pages').action, 'Search pages');
});

test('a call waiting for approval says what it wants to do, not that it did it (U2-05)', () => {
  const edit = { name: 'filesystem__fs_edit', arguments: { path: 'calc.py', old_string: 'a - b', new_string: 'a + b' } };
  const card = { connector_id: 'filesystem', tool_name: 'fs_edit', input: { new_string: 'a + b', old_string: 'a - b', path: 'calc.py' } };
  assert.ok(awaitsApproval(edit, [card]), 'the same call, its keys in another order');
  assert.ok(!awaitsApproval(edit, [{ ...card, input: { path: 'other.py' } }]), 'another call of the same tool');
  assert.ok(!awaitsApproval(edit, []));
  assert.ok(awaitsApproval({ name: 'run_code', arguments: { code: 'print(1)' } }, [{ connector_id: 'sandbox', tool_name: 'run_code', input: { code: 'print(1)' } }]));
  const page = { engine: 'html', source: '<h1>Rainfall</h1>' };
  assert.ok(awaitsApproval({ name: 'make_animation', arguments: page }, [{ connector_id: 'sandbox', tool_name: 'make_animation', input: page }]));
  assert.equal(wantsLabel('make_animation'), 'Wants to run an animation’s code');
  assert.ok(awaitsApproval({ name: 'terminal_start', arguments: { command: 'npm run dev' } }, [{ connector_id: 'terminal', tool_name: 'start', input: { command: 'npm run dev' } }]));
  assert.equal(wantsLabel('bash__run'), 'Wants to run a command');
  assert.equal(wantsLabel('filesystem__fs_edit'), 'Wants to edit a file');
  assert.equal(wantsLabel('some_mcp__tool'), 'Waiting for your approval');
  assert.deepEqual(pendingLabel('canvas_try', 1), { connector: '', action: 'Trying the app', counted: false });
  assert.deepEqual(pendingLabel('canvas_review', 0), { connector: '', action: 'Checking the app against your request', counted: false });
});

test('a long call says what is being written, and counts from five lines on', () => {
  assert.deepEqual(pendingLabel('run_code', 4), { connector: '', action: 'Writing code', counted: false });
  assert.deepEqual(pendingLabel('canvas', 312), { connector: '', action: 'Writing', counted: true });
});

test('a step under way never says it is done, and one that asks first never says it runs', () => {
  assert.equal(toolLabel('web_search').action, 'Searched the web');
  assert.equal(toolLabel('web_search', true).action, 'Searching the web');
  assert.equal(toolLabel('ask_user', true).action, 'Asking you');
  assert.deepEqual(pendingLabel('filesystem__fs_read', 0), { connector: '', action: 'Reading a file', counted: false });
  assert.equal(pendingLabel('bash__run', 1).action, 'Preparing a command');
  assert.equal(pendingLabel('browser_act', 1).action, 'Wants to use a page');
  // A connection's tool has only the name the connection gave it.
  assert.deepEqual(pendingLabel('mcp-notion__search_pages', 0), { connector: 'Notion', action: 'Search pages', counted: false });
});

/** The tools the engine answers itself, by the names a call carries, read from its own table. */
function engineTools(): string[] {
  const root = 'src-tauri/src/chat';
  const files = (readdirSync(root, { recursive: true } as never) as unknown as string[]).filter((f) => f.endsWith('.rs') && !f.includes('test'));
  const consts = files.map((file) => ({ file, values: new Map([...readFileSync(`${root}/${file}`, 'utf8').matchAll(/const ([A-Z_]+): &str\s*=\s*"([a-z_]+)"/g)].map((m) => [m[1]!, m[2]!])) }));
  const lookUp = (module: string, name: string) => {
    const found = consts.filter((c) => c.values.has(name));
    const own = found.find((c) => new RegExp(`(^|/)${module}(\\.rs|/)`).test(c.file)) ?? found[0];
    return own?.values.get(name);
  };
  const table = /fn table\(\)[\s\S]*?\n\}/.exec(readFileSync(`${root}/turn/engine/handlers.rs`, 'utf8'))![0];
  const inTable = [...table.matchAll(/t\.insert\(\s*(?:[a-z_:]*?([a-z_]+)::)?([A-Z_]+),/g)].map((m) => lookUp(m[1] ?? '', m[2]!));
  const builtins = [...readFileSync(`${root}/base/tool_names.rs`, 'utf8').matchAll(/const [A-Z_]+: &str = "([a-z_]+)"/g)].map((m) => m[1]);
  return [...new Set([...inTable, ...builtins])].map((name) => name ?? 'a name that was not found');
}

test('every tool of the app has a name of its own, which is translated', () => {
  const tools = engineTools();
  assert.ok(tools.length > 50 && tools.includes('fold_context') && tools.includes('terminal_start'), `${tools}`);
  const inCatalog = new Set<string>(catalog);
  for (const name of tools) {
    const { action } = toolLabel(name);
    assert.ok(action !== humanize(name) && inCatalog.has(action), `${name}: "${action}"`);
    const doing = toolLabel(name, true).action;
    assert.ok(doing !== action && inCatalog.has(doing), `${name} while it runs: "${doing}"`);
  }
  // So does what the person always allows (Settings).
  for (const name of Object.keys(WANTS)) assert.ok(inCatalog.has(grantLabel(name).name) && !grantLabel(name).connection, name);
});

test('grants read as plain names, never as their stored ones (R3.18)', () => {
  assert.deepEqual(grantLabel('task_commands'), { name: 'Isolated commands in the chat’s folder', connection: '' });
  assert.deepEqual(grantLabel('without_isolation'), { name: 'Edit files and run commands without isolation', connection: '' });
  assert.deepEqual(grantLabel('network_commands'), { name: 'Isolated commands that can use the network', connection: '' });
  assert.deepEqual(grantLabel('bash__run'), { name: 'Run commands', connection: '' });
  assert.deepEqual(grantLabel('terminal__start'), { name: 'Start commands', connection: '' });
  assert.deepEqual(grantLabel('without_isolation'), { name: 'Edit files and run commands without isolation', connection: '' });
  assert.deepEqual(grantLabel('site:example.invalid'), { name: 'Act on a website', connection: 'example.invalid' });
  assert.deepEqual(grantLabel('isolated_code:run_code'), { name: 'Run code', connection: '' });
  assert.deepEqual(grantLabel('message_agent:a1'), { name: 'Set another agent to work', connection: '' });
  assert.deepEqual(grantLabel('machine:a1'), { name: 'Act on websites from the agent’s machine', connection: '' });
  // Any other tool: its action in words, with its connection.
  assert.deepEqual(grantLabel('mcp-github__create_issue'), { name: 'Create issue', connection: 'Github' });
  assert.deepEqual(grantLabel('browser__fetch'), { name: 'Fetch', connection: 'Web' });
  for (const name of ['task_commands', 'agent_task_commands', 'bash__run', 'terminal__start', 'filesystem__fs_write']) assert.ok(!grantLabel(name).name.includes('_'), name);
});
