import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { autocompleteOn, finishNotificationsOn, followUpsOn, temporaryByDefault, chatApproval } from '../core/state';
import { storedMaterial } from '../theme/appearance';
import { themePref } from '../theme/stored-theme';
import { vimEnabled } from '../ui/vim';
import { escStopsReply } from '../chat/esc-order';
import { suggestActions, programmer, showAdvanced, showDisclaimer } from '../core/prefs';
import { SECTIONS, SETTINGS, advancedNames, hasAdvanced, searchSettings, sectionDef, sectionSettings, similarSettings, visibleSections } from './schema';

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

test('Basic: seven sections, and twenty-six settings with the switch, as the schema declares', () => {
  assert.deepEqual(
    visibleSections(false).map((s) => s.label),
    ['Profile', 'Chat', 'Appearance', 'Model', 'Voice', 'Privacy & permissions', 'Updates']
  );
  assert.ok(
    visibleSections(false).every((s) => s.group === ''),
    'the basic sections have no heading'
  );
  // What the dialog shows with the switch off: each basic section's basic settings, plus the
  // switch itself at the foot of the navigation.
  const shown = [...visibleSections(false).flatMap((s) => sectionSettings(s.id, false)), ...SETTINGS.filter((s) => s.section === null)];
  // Sixteen since Recently deleted became basic (UX audit U1-05); seventeen with Loading
  // animation, which the owner wants in plain sight (activity-loaders D4); twenty-three since the
  // switches about chats are together in Chat (`settings-in-order` D3);
  // twenty-six with the version, the automatic check and the month's spending (`settings-plain-words`).
  assert.equal(shown.length, 26);
  assert.deepEqual(
    sectionSettings('chat', false).map((s) => s.id),
    ['suggest-actions', 'autocomplete-as-you-type', 'suggest-follow-ups', 'answer-widgets', 'new-chats-are-temporary', 'mistakes-note']
  );
  assert.ok(
    shown.some((s) => s.id === 'recently-deleted'),
    'Recently deleted shows in simple mode'
  );
  assert.deepEqual(
    shown.map((s) => s.id).sort(),
    SETTINGS.filter((s) => s.level === 'basic')
      .map((s) => s.id)
      .sort()
  );
  assert.deepEqual(
    SETTINGS.filter((s) => s.section === null).map((s) => s.id),
    ['show-advanced-options']
  );
  // Voice has its own section since `settings-in-order`, which replaces decision B8.
  assert.deepEqual(
    sectionSettings('model', false).map((s) => s.id),
    ['providers-and-api-keys', 'spent-this-month', 'built-in-models']
  );
  assert.deepEqual(
    sectionSettings('updates', false).map((s) => s.id),
    ['app-version', 'check-for-updates-at-start']
  );
  assert.deepEqual(
    sectionSettings('voice', false).map((s) => s.id),
    ['speech-to-text', 'text-to-speech']
  );
});

test('with the switch on, every setting is in a listed section and drawn there', () => {
  const listed = visibleSections(true);
  assert.equal(listed.length, SECTIONS.length);
  assert.deepEqual([...new Set(listed.map((s) => s.group))], ['', 'Advanced']);
  // Connections are set up in Ligações (R2.8), so there is no Connections section.
  assert.deepEqual(
    listed.filter((s) => s.level === 'advanced').map((s) => s.id),
    ['code', 'search', 'agents', 'shortcuts', 'developer']
  );
  for (const s of SETTINGS) {
    if (s.section === null) continue;
    assert.ok(
      listed.some((l) => l.id === s.section),
      `${s.id}'s section is listed`
    );
    assert.ok(sectionSettings(s.section, true).includes(s), `${s.id} is drawn`);
    assert.equal(sectionDef(s.section).id, s.section);
  }
  // Without the switch, an advanced setting is drawn nowhere until asked for.
  for (const s of SETTINGS.filter((x) => x.level === 'advanced')) {
    assert.ok(!visibleSections(false).some((v) => sectionSettings(v.id, false).includes(s)), `${s.id} hidden in Basic`);
    assert.ok(s.section && (hasAdvanced(s.section) || sectionDef(s.section).level === 'advanced'), `${s.id} can be shown`);
  }
  assert.ok(hasAdvanced('privacy'));
});

test('the search finds advanced settings in Basic, with their level, and the switch', () => {
  const vault = searchSettings('vault');
  assert.deepEqual(
    vault.map((s) => [s.id, s.level, s.section]),
    [['vault', 'advanced', 'agents']]
  );
  assert.ok(searchSettings('advanced').some((s) => s.id === 'show-advanced-options'));
  // Every setting, whatever its level, is found by its label.
  for (const s of SETTINGS) assert.ok(searchSettings(s.label).includes(s), s.id);
});

test('defaults kept in the window match the preferences with nothing stored', () => {
  const declared = (id: string) => {
    const v = SETTINGS.find((s) => s.id === id)?.value;
    assert.ok(v && (v.type === 'switch' || v.type === 'choice'), `${id} has a single default`);
    return v.default;
  };
  assert.equal(declared('notify-when-a-reply-is-ready'), finishNotificationsOn());
  assert.equal(declared('suggest-actions'), suggestActions.get());
  assert.equal(declared('suggest-follow-ups'), followUpsOn());
  assert.equal(declared('autocomplete-as-you-type'), autocompleteOn());
  assert.equal(declared('new-chats-are-temporary'), temporaryByDefault());
  assert.equal(declared('mistakes-note'), showDisclaimer.get());
  assert.equal(declared('chat-approval'), chatApproval.get());
  assert.equal(declared('vim-keys'), vimEnabled());
  assert.equal(declared('esc-stops-reply'), escStopsReply.get());
  assert.equal(declared('theme'), themePref.get());
  assert.equal(declared('material'), storedMaterial());
  // Off on a new install (the canonical vision).
  assert.equal(declared('show-advanced-options'), showAdvanced.get());
  assert.equal(showAdvanced.get(), false);
  // The welcome's switch, offered again in Profile (R2.7): off until the user says so.
  assert.equal(declared('i-m-a-programmer'), programmer.get());
  assert.equal(programmer.get(), false);
});

test('the search also finds a setting by its label or keywords in the interface language', () => {
  const pt: Record<string, string> = {
    'I’m a programmer': 'Sou programador',
    'programmer developer coding code repository git sidebar': 'programador desenvolvedor programação código repositório git barra lateral',
  };
  const translated = (text: string) => pt[text] ?? null;
  assert.deepEqual(
    searchSettings('programador', translated).map((s) => s.id),
    ['i-m-a-programmer']
  );
  assert.deepEqual(
    searchSettings('sou programador', translated).map((s) => s.id),
    ['i-m-a-programmer']
  );
  // English still works with the interface in another language.
  assert.ok(searchSettings('programmer', translated).some((s) => s.id === 'i-m-a-programmer'));
});

test('ordinary words in Portuguese find a setting, with or without accents, in a sentence too', () => {
  const pt: Record<string, string> = JSON.parse(readFileSync(join(cwd(), 'src-tauri', 'i18n', 'pt.json'), 'utf8'));
  const translated = (text: string) => pt[text] ?? null;
  const found = (query: string) => searchSettings(query, translated).map((s) => s.id);
  for (const [query, id] of [
    ['voz', 'text-to-speech'],
    ['gasto', 'spent-this-month'],
    ['versão', 'app-version'],
    ['atualizar', 'app-version'],
    ['apagar todos', 'your-data'],
    ['gasto', 'model-prices'],
    ['dinheiro', 'model-prices'],
    ['chave', 'providers-and-api-keys'],
    ['chatgpt', 'providers-and-api-keys'],
    ['língua', 'language'],
    ['lingua', 'language'],
    ['historico', 'your-data'],
    ['apagar', 'recently-deleted'],
    ['lixo', 'recently-deleted'],
    ['notificações', 'notify-when-a-reply-is-ready'],
    ['som', 'notify-when-a-reply-is-ready'],
    ['palavra-passe', 'vault'],
    ['rato', 'computer-use'],
  ] as const)
    assert.ok(found(query).includes(id), `${query} finds ${id}: ${found(query)}`);
  const similar = (query: string) => similarSettings(query, translated).map((s) => s.id);
  assert.deepEqual(similar('quero mudar o tamanho das letras'), ['readability']);
  assert.ok(similar('apagar tudo').includes('recently-deleted'));
  assert.ok(similar('apagar tudo').includes('your-data'));
  assert.ok(similar('quanto gastei').includes('spent-this-month'));
  assert.deepEqual(similar('zzqx'), []);
  assert.deepEqual(similar('o a de'), []);
});

test('the closed advanced line names the four people look for most, and counts the others', () => {
  const behind = (section: 'privacy' | 'chat' | 'updates') => advancedNames(sectionSettings(section, true).filter((s) => s.level === 'advanced'));
  const { names, more } = behind('privacy');
  assert.deepEqual([...names].sort(), ['Activity log', 'Computer use', 'Encrypt data', 'Storage and backups']);
  assert.equal(more, sectionSettings('privacy', true).filter((s) => s.level === 'advanced').length - 4);
  // A sentence is never a name, and is counted.
  assert.deepEqual(advancedNames([{ id: 'always-ask-to-send', label: 'Always ask before sending messages and paying' }]), { names: [], more: 1 });
  assert.deepEqual(behind('chat'), { names: ['Open links in Cortex’s browser'], more: 0 });
});

test('what is for specialists is advanced, and stays findable by its old name', () => {
  const special = SETTINGS.filter((s) => s.specialist);
  assert.deepEqual(
    special.map((s) => s.id),
    ['decisor-model', 'send-all-tools', 'always-allow-live-panels', 'task-commands-image', 'task-commands-programs', 'agent-needs-local-model', 'show-outside-runs', 'approve-outside-runs']
  );
  assert.ok(special.every((s) => s.level === 'advanced'));
  // Never a whole section: its end would be all there is of it.
  for (const s of special)
    assert.ok(
      sectionSettings(s.section!, true).some((other) => !other.specialist),
      s.id
    );
  assert.ok(searchSettings('Decisor').some((s) => s.id === 'decisor-model'));
});
