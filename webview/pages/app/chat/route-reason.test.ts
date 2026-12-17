/** The reason by a reply Automático routed (R5.8): an info button in simple mode, a pill in advanced. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { RouteNote, RouteReason } from '../core/generated/ipc';
import pt from '../../../../src-tauri/i18n/pt.json';
import { load, translate } from '../core/i18n';
import { IMAGE_STAYS_ERRORS, PRIVATE_CHAT, PRIVATE_CHAT_BODY, LEFT_OUT_NOTICES, REASON, ROUTE_NOTICES, routeView, STAY_HERE_ERRORS } from './route-reason';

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
  for (const pattern of [...ROUTE_NOTICES, ...LEFT_OUT_NOTICES, ...STAY_HERE_ERRORS, ...IMAGE_STAYS_ERRORS, PRIVATE_CHAT, PRIVATE_CHAT_BODY, 'Use the local model', 'Turn off Private']) {
    const said = pattern.replace('{0}', '“Payroll Q4”');
    const shown = translate(said);
    assert.ok(shown && shown !== said, `"${pattern}" is translated`);
    if (pattern.includes('{0}')) assert.ok(shown.includes('Payroll Q4'), shown);
  }
});
