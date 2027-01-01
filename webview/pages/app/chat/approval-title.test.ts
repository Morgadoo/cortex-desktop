/**
 * The approval card asks in words who wants to act and what it would do: never "Allow Computer
 * to use Computer?" (the R6.4 run's card).
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { TOOL_CHOICES } from '../pages/agent-tool-choices';
import { approvalFields, askerOf, approvalTarget, approvalTitle, changeFolder, namedFiles, codePreview, domainsOf } from './approval-title';
import { humanize } from './tool-labels';

test('approval previews fit three lines and disclose long scripts', () => {
  assert.equal(codePreview('node -e "test()"'), 'node -e "test()"');
  assert.equal(codePreview("node <<'EOF'\nread()\ntest()\nmore()\nEOF"), "node <<'EOF'\nread()\ntest()…");
  assert.equal(codePreview('x'.repeat(500)).length, 241);
});

test('email counts hidden recipients and details preserve nested values as text', () => {
  const request = { connector_id: 'email', tool_name: 'send_email', input: { to: ['first'], bcc: ['second'] } };
  assert.equal(approvalTitle(request, null), 'Send email to 2 people?');
  assert.deepEqual(approvalFields({ data: [{ body: '<sample>' }] }), [['Data › 1 › Body', '<sample>']]);
  assert.equal(approvalTarget({ title: 'Morning\nbrief' }), 'Morning brief');
  assert.equal(approvalTarget({ path: 'folder/report.txt' }), 'report.txt');
  assert.equal(approvalTarget({ subject: 'Hours', to: 'ana@example.org' }), 'ana@example.org');
  assert.equal(approvalTarget({ to: ['ana@example.org', 'rui@example.org'] }), 'ana@example.org, rui@example.org');
  assert.equal(approvalTarget({ to: Array(9).fill('ana@example.org') }).endsWith('…'), true, 'a cut list says that it is cut');
});

test('a card about many files names the first ones and counts the others', () => {
  const paths = Array.from({ length: 1000 }, (_, i) => `notes/${i}.txt`);
  assert.deepEqual(namedFiles({ paths }), { shown: paths.slice(0, 5), more: 995 });
  assert.deepEqual(namedFiles({ moves: [{ from: 'a.txt', to: 'done/a.md' }] }), { shown: ['a.txt → done/a.md'], more: 0 });
  assert.equal(namedFiles({ path: 'a.txt' }), null);
});

test('asking to change a folder names it, and says what can be undone', () => {
  const ask = (undoesCommands: boolean) => ({ connector_id: null, tool_name: 'request_capability', input: { changeFolder: '/home/someone/Notes', undoesCommands } });
  assert.equal(approvalTitle(ask(true), null), 'Allow this chat to change files in Notes?');
  assert.equal(approvalTitle(ask(true), { name: 'Tidy', machine: false }), 'Allow the agent Tidy to change files in Notes?');
  assert.deepEqual(changeFolder(ask(false)), { path: '/home/someone/Notes', name: 'Notes', undoesCommands: false });
  assert.equal(changeFolder({ tool_name: 'request_capability', input: { tool: 'rates' } }), null);
});

const screen = (action: string) => ({ connector_id: 'computer', tool_name: 'computer', input: { action, x: 1, y: 2 } });

test("a screen action names the agent, and its machine's screen when it has one", () => {
  const forms = { name: 'Preenche Forms', machine: true };
  assert.equal(approvalTitle(screen('click'), forms), "Allow the agent Preenche Forms to click on its machine's screen?");
  assert.equal(approvalTitle(screen('type'), forms), 'Allow the agent Preenche Forms to type on its machine?');
  assert.equal(approvalTitle(screen('start_machine'), forms), 'Allow the agent Preenche Forms to start its machine?');
  assert.equal(approvalTitle(screen('scroll'), forms), "Allow the agent Preenche Forms to use its machine's screen?");
  assert.equal(approvalTitle(screen('right_click'), { name: 'Helper', machine: false }), 'Allow the agent Helper to click on your screen?');
  assert.equal(approvalTitle(screen('key'), null), 'Allow the assistant to type on your computer?');
  assert.equal(approvalTitle(screen('move'), null), 'Allow the assistant to use your screen?');
});

test('a built-in call says what it does; without an agent, the assistant asks', () => {
  const write = { connector_id: 'filesystem', tool_name: 'fs_write', input: {} };
  assert.equal(approvalTitle(write, null), 'Allow the assistant to write a file?');
  assert.equal(approvalTitle(write, { name: 'Writer', machine: false }), 'Allow the agent Writer to write a file?');
  assert.equal(approvalTitle({ connector_id: null, tool_name: 'schedule_task', input: {} }, null), 'Allow the assistant to create a routine?');
});

test('a message to another agent names both', () => {
  const message = { connector_id: null, tool_name: 'message_agent', input: { agent: 'Ana', message: 'Post it' } };
  assert.equal(approvalTitle(message, null), 'Allow the assistant to set the agent Ana to work?');
  assert.equal(approvalTitle(message, { name: 'Bruno', machine: false }), 'Allow the agent Bruno to set the agent Ana to work?');
});

test('the agent that acts is the one the request names, else the one of its chat', () => {
  const agents = [
    { id: 'a', name: 'Ana', machine: {} },
    { id: 'b', name: 'Bruno' },
  ];
  assert.deepEqual(askerOf({ agent: 'Ana' }, 'b', agents), { name: 'Ana', machine: true });
  assert.deepEqual(askerOf({ agent: 'Gone' }, 'b', agents), { name: 'Gone', machine: false });
  assert.deepEqual(askerOf({ agent: null }, 'b', agents), { name: 'Bruno', machine: false });
  assert.equal(askerOf({}, undefined, agents), null);
});

test("an animation asks to run its code, as the assistant's or an agent's", () => {
  const animation = { connector_id: 'sandbox', tool_name: 'make_animation', input: { engine: 'manim', source: 'class Main: pass' } };
  assert.equal(approvalTitle(animation, null), 'Allow the assistant to run this animation’s code?');
  assert.equal(approvalTitle(animation, { name: 'Animator', machine: false }), 'Allow the agent Animator to run this animation’s code?');
});

test("a Ligação's tool keeps its own name, with the Ligação's", () => {
  const send = { connector_id: 'mcp-gmail', tool_name: 'send_email', input: {} };
  assert.equal(approvalTitle(send, null), 'Allow the assistant to use Send email from Gmail?');
  assert.equal(approvalTitle(send, { name: 'Mailer', machine: false }), 'Allow the agent Mailer to use Send email from Gmail?');
  assert.equal(approvalTitle({ connector_id: null, tool_name: 'odd_tool', input: {} }, null), 'Allow the assistant to use Odd tool?');
});

test("a domain an agent machine's proxy refused is named with the agent that tried it", () => {
  const blocked = { connector_id: 'machine', tool_name: 'allow_domain', input: { domain: 'example.org' } };
  assert.equal(approvalTitle(blocked, { name: 'Preenche Forms', machine: true }), 'The agent Preenche Forms tried to reach example.org');
  assert.equal(approvalTitle(blocked, null), 'The agent tried to reach example.org');
});

test('sites refused together are one card that counts them (agent-computer-ux)', () => {
  const input = { domain: 'a.example', domains: ['a.example', 'b.example', 'c.example'] };
  const several = { connector_id: 'machine', tool_name: 'allow_domain', input };
  assert.equal(approvalTitle(several, { name: 'Navegador', machine: true }), 'The agent Navegador tried to reach 3 sites');
  assert.equal(approvalTitle(several, null), 'The agent tried to reach 3 sites');
  assert.deepEqual(domainsOf(input), ['a.example', 'b.example', 'c.example']);
  assert.deepEqual(domainsOf({ domain: 'x.example' }), ['x.example']);
  assert.deepEqual(domainsOf(null), []);
});

test('no card of the app’s own tools shows the name the model calls them by', () => {
  // The ones that may ask by themselves, and those an agent can be told to ask about first.
  const asks = ['promote_tool', 'request_capability', 'create_tool', 'retire_tool', 'notes_create', 'notes_append', 'notes_patch', 'manage_agents', 'propose_change', 'video_evidence'];
  const connectors = { filesystem: ['fs_read', 'fs_search'], email: ['search_messages', 'read_message'], feeds: ['feeds_read'] };
  const choices = TOOL_CHOICES.map((t) => t.id).filter((id) => !['email', 'browser', 'filesystem', 'bash', 'feeds_read'].includes(id));
  const calls = [...[...asks, ...choices].map((name) => [null, name] as const), ...Object.entries(connectors).flatMap(([id, names]) => names.map((name) => [id, name] as const))];
  for (const [connector_id, tool_name] of calls) {
    const raw = humanize(tool_name);
    if (TOOL_CHOICES.some((t) => t.label === raw)) continue; // The same words, and translated.
    for (const asker of [null, { name: 'Tidy', machine: false }]) {
      const title = approvalTitle({ connector_id, tool_name, input: {} }, asker);
      assert.ok(!title.includes(raw), title);
    }
  }
  assert.equal(approvalTitle({ connector_id: null, tool_name: 'promote_tool', input: {} }, null), 'Allow the assistant to keep this tool for all your chats?');
  assert.equal(approvalTitle({ connector_id: 'script', tool_name: 'word_count', input: {} }, null), 'Allow the assistant to use Word count, one of your tools?');
  // A connection's tool with such a name is still the connection's.
  assert.equal(approvalTitle({ connector_id: 'mcp-crm', tool_name: 'web_search', input: {} }, null), 'Allow the assistant to use Web search from Crm?');
});
