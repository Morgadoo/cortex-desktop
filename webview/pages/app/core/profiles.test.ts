import assert from 'node:assert/strict';
import test from 'node:test';
import type { ProfilesView } from './generated/ipc';
import { choiceFor, oneModel, PROFILE_LABEL, PROFILES, profileOf, profileReference } from './profiles';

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
    unreadable: false,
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

test('one model behind all three profiles is offered as one', () => {
  const same = (reference: string | null) => ['fast', 'balanced', 'smart'].map((profile) => ({ profile, reference, name: 'm' }));
  const view = { settings: { private: false }, cloud: same('openai/m'), local: same(null) } as unknown as Parameters<typeof oneModel>[0];
  assert.equal(oneModel(view)?.reference, 'openai/m');
  view.cloud[2]!.reference = 'openai/other';
  assert.equal(oneModel(view), null);
  view.settings.private = true;
  assert.equal(oneModel(view), null);
});
