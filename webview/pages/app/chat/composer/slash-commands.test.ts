import assert from 'node:assert/strict';
import test from 'node:test';
import { load } from '../../core/i18n';
import type { Skill } from '../../core/generated/ipc';
import { slashCommands, slashSkills } from './slash-commands';

const names = (typed: string, now = { inChat: false, attached: false }) => slashCommands(typed, now).map((c) => c.name);
const skill = (name: string, over: Partial<Skill> = {}) => ({ name, description: '', origin: 'builtin', enabled: true, ...over }) as Skill;

load({ 'Choose the model': 'Escolhe o modelo', 'Write or improve an email or a message.': 'Escreve ou melhora um email ou uma mensagem.' }, 'pt');

test('lists only the commands that can do something now', () => {
  assert.deepEqual(names(''), ['new', 'temporary', 'model', 'voice']);
  assert.ok(names('', { inChat: false, attached: true }).includes('clear'));
  assert.ok(names('', { inChat: true, attached: false }).includes('export'));
});

test('finds a command by its name or by the words of the line on screen', () => {
  assert.deepEqual(names('mod'), ['model']);
  assert.deepEqual(names('escolhe'), ['model']);
  assert.deepEqual(names('xyz'), []);
});

test('lists the skills that are on, the most used first', () => {
  const skills = [skill('deep-research'), skill('write-email'), skill('data-analysis', { enabled: false })];
  assert.deepEqual(
    slashSkills('', skills, { 'write-email': 2 }).map((s) => s.name),
    ['write-email', 'deep-research']
  );
  assert.deepEqual(
    slashSkills('mensagem', skills, {}).map((s) => s.name),
    ['write-email']
  );
});
