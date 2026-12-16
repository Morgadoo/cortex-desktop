import assert from 'node:assert/strict';
import test from 'node:test';
import pt from '../../../../src-tauri/i18n/pt.json';
import { load, translate } from './i18n';

const ptText = pt as Record<string, string>;
const word = (key: string): string => {
  const value = ptText[key];
  assert.ok(value, `pt.json has "${key}"`);
  return value;
};

test('interface text is translated, whitespace around it kept', () => {
  load(ptText);
  assert.equal(translate('Settings'), word('Settings'));
  assert.equal(translate('  Settings \n'), `  ${word('Settings')} \n`);
});

test('templates keep inserted values and translate inserted interface words', () => {
  load(ptText);
  assert.equal(translate('Good morning. Ready when you are'), word('{0}. Ready when you are').replace('{0}', word('Good morning')));
  assert.equal(translate('90 conversations, 6.7 MB on this device.'), word('{0} conversations, {1} on this device.').replace('{0}', '90').replace('{1}', '6.7 MB'));
});

test('what users write is not catalog text', () => {
  load(ptText);
  assert.equal(translate('My trip to Porto'), null);
  assert.equal(translate('42'), null);
  assert.equal(translate(''), null);
});

test('placeholders may move in the translation', () => {
  load({ '{0} of {1}': '{1}: {0}' });
  assert.equal(translate('3 of 9'), '9: 3');
});

test('strings that used to stay in English are in the catalog', () => {
  load(ptText);
  // The approval modes, the model menu's tag and the theme buttons.
  for (const key of ['Auto', 'Accept edits', 'reasoning', 'Light', 'Dark', 'System', 'Weekly', 'Details', 'More', 'Composer’s model']) assert.equal(translate(key), word(key));
  assert.equal(translate('Accept edits'), 'Aceitar edições');
  // A project's home, with or without an icon before it (the icon is a text node of its own).
  assert.equal(translate('New chat in Viagem a Lisboa'), 'Novo chat em Viagem a Lisboa');
  // The scheduled tasks' tabs: the state and its count are one phrase.
  assert.equal(translate('Scheduled 3'), 'Agendadas 3');
  assert.equal(translate('Paused 0'), 'Em pausa 0');
  assert.equal(translate('Done 12'), 'Concluídas 12');
});

test('a more specific template wins over a shorter one that also fits', () => {
  load({ 'Version {0}': 'Versão {0}', 'Version {0} of {1}': 'Versão {0} de {1}' });
  assert.equal(translate('Version 2 of 2'), 'Versão 2 de 2');
  assert.equal(translate('Version 3'), 'Versão 3');
});
