/** What a sync did is said in the interface's language, each count with its own plural form. */
import assert from 'node:assert/strict';
import test from 'node:test';
import ar from '../../../../src-tauri/i18n/ar.json';
import pt from '../../../../src-tauri/i18n/pt.json';
import { load, translate } from './i18n';
import { syncTotals } from './sync-totals';

const none = { sent: 0, received: 0, deleted: 0, conflicts: 0, errors: 0 };

test('only what happened is said, and nothing at all is said too', () => {
  load({}, 'en');
  assert.equal(syncTotals({ ...none, sent: 2, received: 1 }), '2 sent · 1 received');
  assert.equal(syncTotals({ sent: 0, received: 0, deleted: 3, conflicts: 1, errors: 1 }), '3 deleted · 1 kept in two versions · 1 error');
  assert.equal(syncTotals(none), 'Everything was already in sync.');
});

test('a translated line has no English left, in one or several', () => {
  load(pt, 'pt');
  assert.equal(syncTotals({ sent: 2, received: 1, deleted: 1, conflicts: 2, errors: 1 }), '2 enviados · 1 recebido · 1 eliminado · 2 guardados em duas versões · 1 erro');
  assert.equal(translate(`Last sync 31/12/2026, 10:00: ${syncTotals({ ...none, sent: 1 })}`), 'Última sincronização 31/12/2026, 10:00: 1 enviado');
  assert.equal(translate('Last sync 31/12/2026, 10:00'), 'Última sincronização 31/12/2026, 10:00');
  load(ar, 'ar');
  for (const n of [1, 2, 3, 11, 100]) assert.ok(!/[a-z]/i.test(syncTotals({ sent: n, received: n, deleted: n, conflicts: n, errors: n })));
  assert.ok(!/[a-z]/i.test(syncTotals(none)));
});
