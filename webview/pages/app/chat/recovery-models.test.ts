/** What a failed reply offers: which failures, and which models under which privacy (`blocked-model`). */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { ModelView, ProfilesView } from '../core/generated/ipc';
import { PROVIDER_SENTENCES } from './error-text';
import { continuesFirst, offersAnotherModel, recoveryModels } from './recovery-models';

const model = (reference: string): ModelView => ({ reference, vendor: reference.split('/')[0]!, providerLabel: 'A service', id: reference, name: reference, reasoning: false, tools: true, contextWindow: null });
const models = ['openai/failed', 'openai/sibling', 'openai/extra', 'mistral/other', 'ollama/here', 'acp/claude-code'].map(model);
const view = (privateOn: boolean): ProfilesView =>
  ({
    settings: { private: privateOn },
    cloud: [
      { profile: 'fast', reference: 'openai/failed' },
      { profile: 'balanced', reference: 'openai/sibling' },
      { profile: 'smart', reference: 'mistral/other' },
    ],
    local: [],
    localModels: [{ reference: 'ollama/here' }],
  }) as unknown as ProfilesView;
const names = (list: ModelView[]) => list.map((m) => m.reference);
const offer = (over: Partial<Parameters<typeof recoveryModels>[0]> = {}) => recoveryModels({ models, view: view(false), confidential: false, failed: ['openai/failed'], defaultModel: 'openai/failed', ...over });

test('failures another model can answer offer one; a refused key or a long chat do not', () => {
  const offered = PROVIDER_SENTENCES.filter((s) => offersAnotherModel(`${s} (HTTP 403: detail)`));
  assert.deepEqual(offered, [
    'The provider account is out of credit.',
    'The provider is limiting requests; wait a moment and continue.',
    'The provider has no access to this model right now.',
    'This account is not allowed to use this model; pick another model.',
    'The provider does not offer this model in your country or region.',
    'The provider’s service is having trouble; wait a moment and continue.',
    'The model on this computer stopped. Press Continue to start it again; if it keeps stopping, pick a smaller model.',
    'The model on this computer did not start. Press Continue to try again; if it still does not start, pick a smaller model.',
    'The model server on this computer is not answering. Check that it is running, then press Continue.',
    'The model on this computer could not answer this request. Press Continue to try again, or pick another model.',
  ]);
  // A model on this computer can be started again, so going on with it comes first.
  assert.deepEqual(
    offered.filter((s) => continuesFirst(`${s} (detail)`)),
    offered.slice(6)
  );
  assert.ok(offersAnotherModel('HttpError: error sending request: connection refused'));
  assert.ok(continuesFirst('HttpError: error sending request: connection refused'));
  assert.ok(offersAnotherModel('TimeoutError: the streamed reply sent nothing for 300s'));
  assert.ok(offersAnotherModel('HttpError: Http client error: error decoding response body. The connection broke off 3 times, so the reply was not started again.'));
  assert.ok(!offersAnotherModel('Choose a model first.'));
});

test('the configured models come first, another service before the one that failed', () => {
  const r = offer();
  assert.deepEqual(names(r.failed), ['openai/failed']);
  assert.deepEqual(names(r.yours), ['mistral/other', 'ollama/here', 'openai/sibling']);
  assert.deepEqual(names(r.more), ['openai/extra']);
});

test('Private, a confidential chat or profiles that cannot be read offer only models on this computer', () => {
  for (const r of [offer({ view: view(true) }), offer({ confidential: true })]) assert.deepEqual([...names(r.yours), ...names(r.more)], ['ollama/here']);
  const unread = offer({ view: null });
  assert.deepEqual([...unread.yours, ...unread.more], []);
});

test('with only the failed model there is nothing to offer', () => {
  const r = offer({ models: [model('openai/failed')] });
  assert.deepEqual([...r.yours, ...r.more], []);
});
