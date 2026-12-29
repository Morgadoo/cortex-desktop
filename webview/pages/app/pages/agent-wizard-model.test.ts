/**
 * The agent wizard's flow (R6.7): nothing is saved before the last step, "Connect" comes back to
 * the step it left, and the `ux-47` journey (an agent that reads the email every morning) offers
 * Email and the morning schedule and saves an agent that can use its email, with a daily task.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { Agent, AgentNeeds, Task } from '../core/api';
import { AgentWizard, type Connection, DEFAULT_TOOLS, fromText, scheduleTask, suggestName, suggestedTools, type WizardDeps } from './agent-wizard-model';

/** Whether the promise rejects (this `assert` typing has no `rejects`). */
async function fails(p: Promise<unknown>): Promise<boolean> {
  try {
    await p;
    return false;
  } catch {
    return true;
  }
}

const UX_47 = 'um agente que lê os meus emails todas as manhãs e me resume';

test('a late needs response and an earlier model draft cannot replace a newer purpose', async () => {
  const { wizard } = harness();
  wizard.setText(UX_47);
  const pending = wizard.next();
  wizard.setText('Research the web');
  await pending;
  assert.equal(wizard.step, 1);
  await wizard.next();
  wizard.back();
  wizard.setText('Read my calendar');
  wizard.chooseTemplate(draftOf('Some example'));
  wizard.chooseTemplate(null);
  const { agent } = await wizard.preset();
  assert.equal(agent.description, 'Read my calendar');
  assert.equal(agent.instructions, 'Read my calendar');
  assert.deepEqual(agent.tools, [...DEFAULT_TOOLS]);
});

test('web research suggests search and reading pages within the machine boundary', () => {
  const needs: AgentNeeds['needs'] = [{ connection: 'web', sure: true }];
  assert.deepEqual(suggestedTools(needs, false), ['web_search', 'browser']);
  assert.deepEqual(suggestedTools(needs, true), []);
});

test('Back keeps edited instructions even when a model drafts another version', async () => {
  const { wizard } = harness();
  wizard.setText(UX_47);
  (await wizard.preset()).back?.('Research the web', 'Only use official sources.');
  await wizard.next();
  const { agent } = await wizard.preset();
  assert.equal(agent.description, 'Research the web');
  assert.equal(agent.instructions, 'Only use official sources.');
});

test('a different purpose in Advanced returns to the description before suggesting connections again', async () => {
  const { wizard } = harness();
  wizard.setText(UX_47);
  await wizard.next();
  await wizard.next();
  (await wizard.preset()).back?.('Research the web', 'Check sources.');
  assert.equal(wizard.step, 1);
  assert.deepEqual(wizard.needs, []);
  assert.equal(wizard.suggested, null);
  assert.equal(wizard.when, null);
  assert.equal((await wizard.preset()).prompt, 'Research the web');
  assert.equal((await wizard.preset()).agent.instructions, 'Check sources.');
});

test('creating in a project keeps the link through Advanced and the final save', async () => {
  const { wizard, savedAgents } = harness();
  wizard.projectIds = ['garden'];
  wizard.setText(UX_47);
  assert.deepEqual((await wizard.preset()).agent.projectIds, ['garden']);
  await wizard.next();
  await wizard.next();
  await wizard.create();
  assert.deepEqual(savedAgents[0]?.projectIds, ['garden']);
});

function draftOf(text: string): Agent {
  return { ...fromText(text, '2026-12-17T00:00:00Z'), name: 'Resumo do email', tools: ['web_search'] };
}

/** Deps that record every save and set-up; `ux-47`'s detection unless told otherwise. */
function harness(found: AgentNeeds = { needs: [{ connection: 'email', sure: true }], schedule: { kind: 'daily', time: '08:00' } }) {
  const savedAgents: Agent[] = [];
  const savedTasks: Omit<Task, 'schedule' | 'needsYou' | 'needsChoice' | 'folderRefused'>[] = [];
  const opened: Connection[] = [];
  const ready: Record<Connection, boolean> = { email: false, calendar: false, web: true, files: false };
  let ids = 0;
  const deps: WizardDeps = {
    needs: async () => found,
    draft: async (text) => draftOf(text),
    ready: async () => ({ ...ready }),
    connect: async (c) => {
      opened.push(c);
      ready[c] = true;
    },
    saveAgent: async (a) => savedAgents.push(a),
    saveTask: async (t) => savedTasks.push(t),
    newId: () => `id-${++ids}`,
    now: () => '2026-12-17T08:00:00Z',
    draftWaitMs: 50,
  };
  return { wizard: new AgentWizard(deps), savedAgents, savedTasks, opened, ready };
}

test('nothing is saved before the last step, even when closed on step 3', async () => {
  const { wizard, savedAgents, savedTasks } = harness();
  wizard.setText(UX_47);
  await wizard.next();
  assert.equal(wizard.step, 2);
  await wizard.next();
  assert.equal(wizard.step, 3);
  // Closing here (dropping the wizard) leaves nothing behind.
  assert.equal(savedAgents.length, 0);
  assert.equal(savedTasks.length, 0);
  // The full form's preset is not a save either.
  await wizard.preset();
  assert.equal(savedAgents.length, 0);
});

test('create refuses anywhere but step 3', async () => {
  const { wizard, savedAgents } = harness();
  wizard.setText(UX_47);
  assert.ok(await fails(wizard.create()));
  await wizard.next();
  assert.ok(await fails(wizard.create()));
  assert.equal(savedAgents.length, 0);
});

test('a short description does not go on', async () => {
  const { wizard } = harness();
  wizard.setText('email');
  await wizard.next();
  assert.equal(wizard.step, 1);
});

test('"Connect" opens the set-up and comes back to step 2 with the connection ready', async () => {
  const { wizard, opened, savedAgents } = harness();
  wizard.setText(UX_47);
  await wizard.next();
  assert.deepEqual(wizard.missing(), ['email']);
  await wizard.connect('email');
  assert.deepEqual(opened, ['email']);
  assert.equal(wizard.step, 2);
  assert.equal(wizard.ready.email, true);
  assert.deepEqual(wizard.missing(), []);
  assert.equal(savedAgents.length, 0);
});

test('a routine saves its editable work separately from the creation request', async () => {
  const { wizard, savedTasks } = harness();
  wizard.setText('Cria uma rotina para resumir os meus emails');
  await wizard.next();
  await wizard.next();
  assert.equal((await wizard.preset()).prompt, 'resumir os meus emails');
  wizard.taskPrompt = 'Resume o correio de hoje.';
  await wizard.create();
  assert.equal(savedTasks[0]?.prompt, wizard.taskPrompt);
  // What it may do by itself is for its own page.
  assert.ok(!savedTasks[0]?.allowChanges && !savedTasks[0]?.actOutside);
});

test('the ux-47 journey: Email and the morning schedule are offered, then saved together', async () => {
  const { wizard, savedAgents, savedTasks } = harness();
  wizard.setText(UX_47);
  await wizard.next();
  // Step 2: Email is needed, ticked and not set up: the card shows "Connect Email".
  assert.ok(wizard.offered('email'));
  assert.ok(wizard.ticked.has('email'));
  assert.deepEqual(wizard.missing(), ['email']);
  await wizard.next();
  // Step 3: every day at 08:00 is chosen before anything is saved.
  assert.deepEqual(wizard.when, { kind: 'daily', time: '08:00' });
  assert.equal(savedAgents.length, 0);
  const agent = await wizard.create();
  assert.equal(savedAgents.length, 1);
  assert.ok(agent.tools.includes('email'), 'the agent can use its email');
  assert.ok(agent.tools.includes('web_search'), 'the draft’s own tools stay');
  assert.equal(savedTasks.length, 1);
  assert.equal(savedTasks[0]!.agentId, agent.id);
  assert.equal(savedTasks[0]!.prompt, UX_47);
  assert.deepEqual(savedTasks[0]!.frequency, { kind: 'daily', time: '08:00' });
  assert.ok(await fails(wizard.create()), 'saved once only');
});

test('"Only when I ask" saves no task; an unticked suggestion gives no tool', async () => {
  const { wizard, savedTasks } = harness({ needs: [{ connection: 'email', sure: false }], schedule: null });
  wizard.setText('summarise my messages for me');
  await wizard.next();
  assert.ok(wizard.offered('email'));
  assert.ok(!wizard.ticked.has('email'));
  await wizard.next();
  assert.equal(wizard.when, null);
  const agent = await wizard.create();
  assert.ok(!agent.tools.includes('email'));
  assert.equal(savedTasks.length, 0);
});

test('without a draft the agent is made from the text, with only what it needs, never every tool', async () => {
  const { wizard } = harness();
  (wizard as unknown as { deps: WizardDeps }).deps.draft = () => Promise.reject(new Error('no model'));
  wizard.setText(UX_47);
  await wizard.next();
  await wizard.next();
  const agent = await wizard.create();
  // D9 of `agent-computer-ux`: a trailing "que" is dropped from the suggested name.
  assert.equal(agent.name, 'Um agente');
  assert.equal(agent.instructions, UX_47);
  // U2-02: an empty list would be every tool, terminal and email included.
  assert.deepEqual(agent.tools, ['email']);
});

test('an agent that needs nothing gets the in-app tools only', async () => {
  const { wizard } = harness({ needs: [], schedule: null });
  (wizard as unknown as { deps: WizardDeps }).deps.draft = async (t) => ({ ...draftOf(t), tools: [] });
  wizard.setText('Escreve-me um poema curto quando eu pedir.');
  await wizard.next();
  await wizard.next();
  const agent = await wizard.create();
  assert.deepEqual(agent.tools, [...DEFAULT_TOOLS]);
  for (const risky of ['bash', 'run_code', 'email', 'browser_act', 'filesystem']) assert.ok(!agent.tools.includes(risky), risky);
});

test('"Advanced" carries the schedule, the connections and the model to the full form (U2-02, U2-08)', async () => {
  // The audit's journey: "dias úteis às 09:00", only the web ticked, then Advanced on step 3.
  const weekdays = { kind: 'weekly' as const, days: [0, 1, 2, 3, 4], time: '09:00' };
  const { wizard, savedAgents, savedTasks } = harness({ needs: [{ connection: 'web', sure: true }], schedule: weekdays });
  (wizard as unknown as { deps: WizardDeps }).deps.draft = () => new Promise(() => undefined);
  wizard.setText('Resume os meus feeds de RSS nos dias úteis às 09:00.');
  await wizard.next();
  await wizard.next();
  wizard.model = 'openai/claude-haiku-5-5';
  const preset = await wizard.preset();
  assert.deepEqual(preset.when, weekdays);
  assert.equal(preset.prompt, 'Resume os meus feeds de RSS nos dias úteis às 09:00.');
  assert.deepEqual(preset.agent.tools, ['web_search', 'browser']);
  assert.equal(preset.agent.model, 'openai/claude-haiku-5-5');
  // A draft still on its way is not waited for, and nothing is saved.
  assert.equal(savedAgents.length + savedTasks.length, 0);
  const task = scheduleTask(preset.agent, weekdays, preset.prompt, 't1', '2026-12-17T08:00:00Z');
  assert.equal(task.agentId, preset.agent.id);
  assert.deepEqual(task.frequency, weekdays);
});

test('a template is used as it is, with its connections added and no draft', async () => {
  let drafted = 0;
  const { wizard } = harness({ needs: [{ connection: 'calendar', sure: true }], schedule: null });
  (wizard as unknown as { deps: WizardDeps }).deps.draft = async (t) => {
    drafted++;
    return draftOf(t);
  };
  const template = { ...fromText('Prepara as tuas reuniões.', ''), name: 'Preparação de reuniões', tools: ['calendar_events', 'canvas'] };
  wizard.chooseTemplate(template);
  assert.equal(wizard.text, template.description);
  await wizard.next();
  await wizard.next();
  const agent = await wizard.create();
  assert.equal(drafted, 0);
  assert.equal(agent.name, 'Preparação de reuniões');
  assert.deepEqual(agent.tools, ['calendar_events', 'canvas', 'find_contact']);
});

test('a description gives a short clean name (agent-computer-ux)', () => {
  assert.equal(suggestName('Navegador web: usa o Chromium da sua própria máquina para abrir sites'), 'Navegador web');
  assert.equal(suggestName('Resumo das notícias, todas as manhãs'), 'Resumo das notícias');
  assert.equal(suggestName('Lê os emails de manhã e resume'), 'Lê os emails');
  assert.equal(suggestName('organiser of the downloads - weekly'), 'Organiser');
  assert.equal(suggestName('Prepara as reuniões.'), 'Prepara as reuniões');
  assert.equal(fromText('Navegador web: usa o Chromium', '').name, 'Navegador web');
});

test('the agent gets its own computer only with Podman ready, made once it is saved', async () => {
  const made: string[] = [];
  const { wizard, savedAgents } = harness();
  const deps = (wizard as unknown as { deps: WizardDeps }).deps;
  deps.podman = async () => false;
  deps.createMachine = (id) => made.push(id);
  wizard.setText(UX_47);
  await wizard.next();
  wizard.toggleMachine();
  assert.equal(wizard.machine, false, 'not offered without Podman');
  wizard.back();
  deps.podman = async () => true;
  await wizard.next();
  wizard.toggleMachine();
  assert.equal(wizard.machine, true);
  wizard.ticked.add('web');
  wizard.ticked.add('files');
  assert.equal(wizard.available('web'), false);
  assert.equal(wizard.available('files'), false);
  assert.ok(!wizard.missing().includes('files'));
  await wizard.next();
  const agent = await wizard.create();
  assert.ok(agent.tools.length > 0);
  for (const tool of ['web_search', 'browser', 'filesystem']) assert.ok(!agent.tools.includes(tool));
  assert.deepEqual(made, [agent.id]);
  assert.equal(savedAgents.length, 1);
});

test('a routine needs only the connections the person chose, not those guessed from the text', async () => {
  const guessed = harness();
  guessed.wizard.setText(UX_47);
  await guessed.wizard.next();
  await guessed.wizard.next();
  await guessed.wizard.create();
  assert.equal(guessed.savedTasks[0]?.connections, undefined);

  const chosen = harness();
  chosen.wizard.setText(UX_47);
  await chosen.wizard.next();
  await chosen.wizard.connect('email');
  chosen.wizard.toggle('calendar');
  await chosen.wizard.next();
  await chosen.wizard.create();
  assert.deepEqual(chosen.savedTasks[0]?.connections, ['email', 'calendar']);
});
