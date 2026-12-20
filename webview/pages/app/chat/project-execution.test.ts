/** Effective model selection never substitutes an unavailable or unsafe runner. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { ProfilesView, ModelView } from '../core/generated/ipc';
import { resolveExecution } from './project-execution';
const models = ['local/small', 'cloud/large', 'cloud/second'].map((reference) => ({ reference, tools: true, vendor: reference.split('/')[0] })) as ModelView[];
const view = { settings: { private: false }, localModels: [models[0]], local: [{ profile: 'smart', reference: 'local/small' }], cloud: [{ profile: 'smart', reference: 'cloud/large' }] } as ProfilesView;
test('task, role and default resolve in order, even without a repository', () => {
  assert.equal(resolveExecution('local/small', 'profile/smart', 'cloud/second', view, models, ''), 'local/small');
  assert.equal(resolveExecution('', 'profile/smart', 'cloud/second', view, models, ''), 'cloud/large');
  assert.equal(resolveExecution('', null, 'cloud/second', view, models, ''), 'cloud/second');
});
test('missing models, unmediated adapters and private conflicts block submission', () => {
  assert.equal(resolveExecution('missing/model', null, 'local/small', view, models, ''), null);
  assert.equal(resolveExecution('local/small', null, null, view, models, 'acp/missing'), null);
  const local = { ...view, settings: { ...view.settings, private: true } };
  assert.equal(resolveExecution('cloud/large', null, null, local, models, ''), null);
  assert.equal(resolveExecution('profile/smart', null, null, local, models, ''), 'local/small');
});
