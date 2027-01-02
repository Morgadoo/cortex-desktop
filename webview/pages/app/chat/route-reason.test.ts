/** The reason by a reply Automático routed (R5.8): an info button in simple mode, a pill in advanced. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { RouteNote, RouteReason } from '../core/generated/ipc';
import pt from '../../../../src-tauri/i18n/pt.json';
import { load, translate } from '../core/i18n';
import {
  CORRECTED_NOTICE,
  IMAGE_STAYS_ERRORS,
  isPrivateRefusal,
  LEFT_OUT_NOTICES,
  UNREAD_NOTICES,
  NO_CLOUD,
  NO_LOCAL,
  NO_LOCAL_BODY,
  NOT_HERE,
  PRIVATE_CHAT,
  PRIVATE_CHAT_BODY,
  destination,
  privateActions,
  REASON,
  recommendedOffer,
  ROUTE_NOTICES,
  routeView,
  STAY_HERE_ERRORS,
} from './route-reason';

const route: RouteNote = { profile: 'fast', model: 'openai/claude-haiku-5-5', reason: 'simple', decision: 'd-1' };

test('simple mode hides the reason behind an info button; advanced shows the pill', () => {
  const simple = routeView(route, false);
  assert.equal(simple?.kind, 'info');
  assert.equal(simple?.label, 'Fast');
  assert.equal(simple?.reason, 'simple question');
  assert.equal(routeView(route, true)?.kind, 'pill');
});

test('a reply Automático did not route shows nothing', () => {
  assert.equal(routeView(undefined, true), null);
  assert.equal(routeView(null, false), null);
  assert.equal(routeView({ ...route, profile: 'opus' }, true), null);
});

test('"Should have used" offers the three profiles, marking the one that answered or the correction', () => {
  assert.deepEqual(
    routeView(route, false)?.options.map((o) => [o.profile, o.chosen]),
    [
      ['fast', true],
      ['balanced', false],
      ['smart', false],
    ]
  );
  const corrected = routeView({ ...route, corrected: 'smart' }, true);
  assert.equal(corrected?.corrected, 'smart');
  assert.deepEqual(
    corrected?.options.filter((o) => o.chosen).map((o) => o.profile),
    ['smart']
  );
});

test('every reason the backend gives has words', () => {
  const reasons: RouteReason[] = ['simple', 'everyday', 'hard', 'code', 'attachment', 'image', 'long', 'questions', 'analysis', 'escalated', 'sensitive', 'private'];
  for (const r of reasons) assert.ok(REASON[r].length > 3, r);
  assert.equal(routeView({ ...route, reason: 'sensitive' }, true)?.reason, 'personal data stays on this computer');
});

test('every notice before a reply is translated, with its value kept', () => {
  load(pt as Record<string, string>);
  for (const pattern of [CORRECTED_NOTICE, ...ROUTE_NOTICES, ...LEFT_OUT_NOTICES, ...UNREAD_NOTICES, ...STAY_HERE_ERRORS, ...IMAGE_STAYS_ERRORS, PRIVATE_CHAT, PRIVATE_CHAT_BODY, 'Use the local model', 'Turn off Private']) {
    const said = pattern.replace('{0}', '“Payroll Q4”');
    const shown = translate(said);
    assert.ok(shown && shown !== said, `"${pattern}" is translated`);
    if (pattern.includes('{0}')) assert.ok(shown.includes('Payroll Q4'), shown);
  }
});

const here = (profile: 'fast' | 'balanced' | 'smart', sizeMb: number, fits = true, installed = false) => ({ profile, notHere: false, id: `${profile}-model`, name: `${profile} model`, sizeMb, installed, fits });

test('Privado without a model here offers the download and turning it off, never “Use the local model”', () => {
  const fast = here('fast', 2700);
  const balanced = here('balanced', 7300);
  assert.deepEqual(privateActions(true, null), ['useLocal', 'turnOff']);
  assert.deepEqual(privateActions(false, fast), ['download', 'turnOff']);
  assert.deepEqual(privateActions(false, null), ['turnOff'], 'nothing fits: only turning Privado off');
  // Equilibrado when it fits, as the app recommends it; else the smallest that fits.
  assert.equal(recommendedOffer([fast, balanced])?.profile, 'balanced');
  assert.equal(recommendedOffer([fast, here('balanced', 7300, false), here('smart', 9000)])?.profile, 'fast');
  assert.equal(recommendedOffer([here('fast', 2700, true, true)]), null, 'already downloaded');
  assert.equal(recommendedOffer([]), null);
});

test('every way Privado refuses a turn gets the card, and its words are translated', () => {
  for (const e of [PRIVATE_CHAT, NO_LOCAL, NOT_HERE]) assert.ok(isPrivateRefusal(e), e);
  assert.ok(!isPrivateRefusal(NO_CLOUD));
  assert.ok(!isPrivateRefusal('Network error'));
  load(pt as Record<string, string>);
  for (const text of [NO_LOCAL, NOT_HERE, NO_CLOUD, NO_LOCAL_BODY, 'Download {0} ({1})', 'Downloading {0}… {1}%', 'Sending again…']) {
    const said = text.replace('{0}', 'Qwen3.5 4B').replace('{1}', '2.7 GB');
    const shown = translate(said);
    assert.ok(shown && shown !== said, `"${text}" is translated`);
    assert.ok(!/There is no model|Download|Downloading/.test(shown), shown);
  }
});

test('the sentences match the backend’s, word for word', async () => {
  const { readFileSync } = await import('node:fs');
  const rs = (path: string) => readFileSync(`src-tauri/src/chat/models/${path}`, 'utf8');
  assert.ok(rs('profiles.rs').includes(`"${NO_LOCAL}"`), 'profiles::NO_LOCAL');
  assert.ok(rs('profiles.rs').includes(`"${NO_CLOUD}"`), 'profiles::NO_CLOUD');
  assert.ok(rs('local_models/downloads.rs').includes(`"${NOT_HERE}"`), 'local_models::NOT_HERE');
  assert.ok(rs('connect.rs').includes(`"${PRIVATE_CHAT}"`), 'connect::PRIVATE_CHAT');
});

test('turning Privado off names where the message would go (audit C10)', () => {
  const models = [
    { reference: 'anthropic/claude-haiku-5-5', vendor: 'anthropic', providerLabel: 'Anthropic' },
    { reference: 'openai/gpt-x', vendor: 'openai', providerLabel: 'OpenAI' },
    { reference: 'profile/balanced', vendor: 'profile', providerLabel: '' },
  ];
  assert.equal(destination('openai/gpt-x', 'anthropic', models), 'OpenAI', 'a model picked by name: its service');
  assert.equal(destination('profile/balanced', 'anthropic', models), 'Anthropic', "a profile: the profiles' provider");
  assert.equal(destination(null, 'mistral', models), 'mistral', 'unknown label: the id');
  assert.equal(destination('profile/fast', null, models), null);
});
