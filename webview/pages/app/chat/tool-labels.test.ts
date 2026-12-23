import assert from 'node:assert/strict';
import test from 'node:test';
import { argumentHint, awaitsApproval, grantLabel, humanize, toolLabel, wantsLabel } from './tool-labels';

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
});

test('grants read as plain names, never as their stored ones (R3.18)', () => {
  assert.deepEqual(grantLabel('task_commands'), { name: 'Isolated commands in the chat’s folder', connection: '' });
  assert.deepEqual(grantLabel('without_isolation'), { name: 'Edit files and run commands without isolation', connection: '' });
  assert.deepEqual(grantLabel('network_commands'), { name: 'Isolated commands that can use the network', connection: '' });
  assert.deepEqual(grantLabel('bash__run'), { name: 'Run commands', connection: '' });
  assert.deepEqual(grantLabel('terminal__start'), { name: 'Start background commands', connection: '' });
  assert.deepEqual(grantLabel('without_isolation'), { name: 'Edit files and run commands without isolation', connection: '' });
  assert.deepEqual(grantLabel('site:example.invalid'), { name: 'Act on a website', connection: 'example.invalid' });
  assert.deepEqual(grantLabel('machine:a1'), { name: 'Act on websites from the agent’s machine', connection: '' });
  // Any other tool: its action in words, with its connection.
  assert.deepEqual(grantLabel('mcp-github__create_issue'), { name: 'Create issue', connection: 'Github' });
  assert.deepEqual(grantLabel('browser__fetch'), { name: 'Fetch', connection: 'Web' });
  for (const name of ['task_commands', 'agent_task_commands', 'bash__run', 'terminal__start', 'filesystem__fs_write']) assert.ok(!grantLabel(name).name.includes('_'), name);
});
