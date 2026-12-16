import assert from 'node:assert/strict';
import test from 'node:test';
import { clockHour12 } from '../core/clock';
import { autocompleteOn, finishNotificationsOn, followUpsOn, temporaryByDefault } from '../core/state';
import { storedMaterial } from '../theme/appearance';
import { themePref } from '../theme/stored-theme';
import { vimEnabled } from '../ui/vim';
import { SECTIONS, SETTINGS, searchSettings, sectionDef } from './schema';

test('the search finds every setting by its label and by each of its keywords', () => {
  for (const s of SETTINGS) {
    assert.ok(searchSettings(s.label).includes(s), `${s.id} by its label`);
    assert.ok(searchSettings(s.label.toUpperCase()).includes(s), `${s.id} in capitals`);
    for (const word of s.keywords.split(' ')) assert.ok(searchSettings(word).includes(s), `${s.id} by "${word}"`);
  }
});

test('every word must match, hits keep the schema order, and nothing finds nothing', () => {
  assert.deepEqual(
    searchSettings('theme').map((s) => s.id),
    ['theme']
  );
  assert.deepEqual(
    searchSettings('  VIM   keys ').map((s) => s.id),
    ['vim-keys']
  );
  const order = SETTINGS.map((s) => s.id);
  const hits = searchSettings('agent').map((s) => s.id);
  assert.ok(hits.length > 1);
  assert.deepEqual(
    hits,
    order.filter((id) => hits.includes(id))
  );
  assert.deepEqual(searchSettings('zzqx'), []);
  assert.deepEqual(searchSettings('theme zzqx'), []);
  assert.deepEqual(searchSettings('   '), []);
});

test('the navigation is today’s: six sections in two groups, each with a definition', () => {
  assert.deepEqual(
    SECTIONS.map((s) => `${s.group}/${s.label}`),
    ['General settings/Profile', 'General settings/Providers & models', 'General settings/Audio', 'App settings/Permissions', 'App settings/General', 'App settings/Appearance']
  );
  for (const s of SETTINGS) {
    assert.equal(sectionDef(s.section).id, s.section);
    assert.ok(s.level === 'basic' || s.level === 'advanced');
  }
});

test('defaults kept in the window match the preferences with nothing stored', () => {
  const declared = (id: string) => {
    const v = SETTINGS.find((s) => s.id === id)?.value;
    assert.ok(v && (v.type === 'switch' || v.type === 'choice'), `${id} has a single default`);
    return v.default;
  };
  assert.equal(declared('notify-when-a-reply-is-ready'), finishNotificationsOn());
  assert.equal(declared('suggest-follow-ups'), followUpsOn());
  assert.equal(declared('autocomplete-as-you-type'), autocompleteOn());
  assert.equal(declared('new-chats-are-temporary'), temporaryByDefault());
  assert.equal(declared('vim-keys'), vimEnabled());
  assert.equal(declared('theme'), themePref.get());
  assert.equal(declared('material'), storedMaterial());
  assert.equal(clockHour12(), undefined);
  assert.equal(declared('clock'), 'auto');
});
