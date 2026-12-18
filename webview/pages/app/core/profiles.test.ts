import assert from 'node:assert/strict';
import test from 'node:test';
import type { ProfilesView } from './generated/ipc';
import { choiceFor, PROFILE_LABEL, PROFILES, profileOf, profileReference } from './profiles';

test('profile references round-trip and other models are not profiles', () => {
  for (const p of PROFILES) assert.equal(profileOf(profileReference(p)), p);
  assert.equal(profileOf('profile/other'), null);
  assert.equal(profileOf('openai/claude-sonnet-5-5'), null);
  assert.equal(profileOf('auto/router'), null);
  assert.equal(profileOf(null), null);
  assert.deepEqual(
    PROFILES.map((p) => PROFILE_LABEL[p]),
    ['Fast', 'Balanced', 'Smart']
  );
});

test('the choice shown follows the Privado switch', () => {
  const view: ProfilesView = {
    settings: { private: false, privateWebSearch: false, provider: null, cloud: {}, local: { fast: null, balanced: null, smart: null } },
    provider: 'openai',
    providers: ['openai'],
    cloud: [{ profile: 'fast', reference: 'openai/claude-haiku-5-5', name: 'claude-haiku-5-5' }],
    local: [{ profile: 'fast', reference: null, name: null }],
    cloudModels: [],
    localModels: [],
    here: [],
  };
  assert.equal(choiceFor(view, 'fast')?.reference, 'openai/claude-haiku-5-5');
  view.settings.private = true;
  assert.equal(choiceFor(view, 'fast')?.reference, null);
});
