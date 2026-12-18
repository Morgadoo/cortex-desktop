/** Who answers with Privado on, as the composer names it and sends it (audit C9). */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { HereModel, ProfilesView } from '../../core/generated/ipc';
import { privateAnswer, privateSendModel } from './private-answer';

const gemma: HereModel = { profile: 'balanced', id: 'gemma-4-12b', name: 'Gemma 4 12B', sizeMb: 7300, installed: false, fits: true } as HereModel;

function view(local: { balanced?: string; fast?: string } = {}): ProfilesView {
  const choice = (profile: 'fast' | 'balanced' | 'smart', reference?: string) => ({ profile, reference: reference ?? null, name: reference ? `Name of ${reference.split('/')[1]}` : null });
  return {
    settings: { private: true, privateWebSearch: false },
    provider: 'anthropic',
    providers: ['anthropic'],
    cloud: [],
    local: [choice('fast', local.fast), choice('balanced', local.balanced), choice('smart')],
    cloudModels: [],
    localModels: [local.balanced, local.fast]
      .filter(Boolean)
      .map((reference) => ({ reference, vendor: 'local', providerLabel: 'This computer', id: reference!.split('/')[1], name: `Name of ${reference!.split('/')[1]}`, reasoning: false, tools: true, contextWindow: null })),
    here: [gemma],
  } as unknown as ProfilesView;
}

test('with a model here, the composer names it, whatever was picked in the cloud', () => {
  const v = view({ balanced: 'local/qwen3.5-4b' });
  assert.deepEqual(privateAnswer(v, 'anthropic/claude-haiku-5-5'), { kind: 'here', reference: 'local/qwen3.5-4b', name: 'Name of qwen3.5-4b' });
  assert.deepEqual(privateAnswer(v, 'profile/balanced'), { kind: 'here', reference: 'local/qwen3.5-4b', name: 'Name of qwen3.5-4b' });
  assert.equal(privateAnswer(v, 'local/qwen3.5-4b').kind, 'here');
  // Only Rápido here: a cloud model gives way to it, the nearest to Equilibrado there is.
  assert.equal((privateAnswer(view({ fast: 'local/small' }), 'anthropic/claude-haiku-5-5') as { reference: string }).reference, 'local/small');
});

test('with no model here, the composer says so and offers the download', () => {
  assert.deepEqual(privateAnswer(view(), 'anthropic/claude-haiku-5-5'), { kind: 'none', offer: gemma });
  // A profile with no model of its own here is not quietly swapped: the backend refuses it.
  assert.equal(privateAnswer(view({ fast: 'local/small' }), 'profile/balanced').kind, 'none');
});

test('what the composer sends is what it names: a cloud model gives way only with Privado on', () => {
  const v = view({ balanced: 'local/qwen3.5-4b' });
  assert.equal(privateSendModel(v, true, 'anthropic/claude-haiku-5-5'), 'local/qwen3.5-4b');
  assert.equal(privateSendModel(v, false, 'anthropic/claude-haiku-5-5'), 'anthropic/claude-haiku-5-5', 'Privado off');
  assert.equal(privateSendModel(null, true, 'anthropic/claude-haiku-5-5'), 'anthropic/claude-haiku-5-5', 'not read yet');
  assert.equal(privateSendModel(v, true, 'profile/smart'), 'profile/smart', 'a profile: the backend keeps it here');
  assert.equal(privateSendModel(v, true, 'auto/router'), 'auto/router', 'Automático: the backend keeps it here');
  // Nothing here: the cloud model stays, and the backend refuses it with the download card.
  assert.equal(privateSendModel(view(), true, 'anthropic/claude-haiku-5-5'), 'anthropic/claude-haiku-5-5');
});
