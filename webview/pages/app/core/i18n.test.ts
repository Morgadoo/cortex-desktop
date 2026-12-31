import assert from 'node:assert/strict';
import test from 'node:test';
import pt from '../../../../src-tauri/i18n/pt.json';
import { load, sentence, translate, translateFailure, translateText } from './i18n';

test('the DOM pass preserves plan text even when it matches the files template', () => {
  load({ '{0} files': '{0} ficheiros' }, 'pt');
  const data = 'Test and package the playable files';
  assert.equal(translate(data), 'Test and package the playable ficheiros');
  const item = { matches: (selector: string) => selector.split(',').includes('.check-item') };
  const node = { data, parentElement: { closest: (selector: string) => (item.matches(selector) ? item : null) } } as unknown as Text;
  translateText(node);
  assert.equal(node.data, data);
});

const ptText = pt as Record<string, string>;
const word = (key: string): string => {
  const value = ptText[key];
  assert.ok(value, `pt.json has "${key}"`);
  return value;
};

test('notification sound names the notification in European Portuguese', () => {
  assert.equal(word('Play a sound with the notification'), 'Tocar um som com a notificação');
});

test('interface text is translated, whitespace around it kept', () => {
  load(ptText);
  assert.equal(translate('Settings'), word('Settings'));
  assert.equal(translate('  Settings \n'), `  ${word('Settings')} \n`);
});

test('a failure that names its file keeps the name and translates the sentence', () => {
  load(ptText);
  for (const said of ['The file is too large to read.', 'The file is damaged.', 'This file is protected with a password or saved in an old Office format. Save it as .docx, .pptx or .xlsx and try again.']) {
    assert.equal(translateFailure(said), word(said));
    assert.equal(translateFailure(`/docs/a: b/report.docx: ${said}`), `/docs/a: b/report.docx: ${word(said)}`);
  }
  assert.equal(translateFailure('report.docx: something else'), 'report.docx: something else');
});

test('templates keep inserted values and translate inserted interface words', () => {
  load(ptText);
  assert.equal(translate('Good morning. Ready when you are'), word('Good morning. Ready when you are'));
  assert.equal(translate('Good morning, Ana. Ready when you are'), word('Good morning, {0}. Ready when you are').replace('{0}', 'Ana'));
  // A plural pair with a second slot: the count picks the form, the size is kept.
  assert.equal(translate('90 chats, 6.7 MB on this device.'), '90 chats, 6.7 MB neste dispositivo.');
  assert.equal(translate('1 chat, 6.7 MB on this device.'), '1 chat, 6.7 MB neste dispositivo.');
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
  // The approval modes (named in plain words since R3.4), the model menu's tag and the theme buttons.
  for (const key of ['Automatic', 'Edits on its own', 'Only plans', 'Asks before editing', 'reasoning', 'Light', 'Dark', 'System', 'Weekly', 'Details', 'More', 'Chat’s model']) assert.equal(translate(key), word(key));
  assert.equal(translate('Edits on its own'), 'Edita sozinho');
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

test('a plural translation picks the language form by the count', () => {
  const ptTools = '{0, plural, one {# ferramenta} many {# de ferramentas} other {# ferramentas}}';
  load({ '{0} tool': ptTools, '{0} tools': ptTools, 'Opened once': '{0, plural, one {Aberto uma vez} other {Aberto # vezes}}' }, 'pt');
  assert.equal(translate('1 tool'), '1 ferramenta');
  assert.equal(translate('0 tools'), '0 ferramentas');
  assert.equal(translate('5 tools'), '5 ferramentas');
  assert.equal(translate('Opened once'), 'Aberto uma vez');
  const arTools = '{0, plural, zero {لا أدوات} one {أداة واحدة} two {أداتان} few {# أدوات} many {# أداة} other {# أداة}}';
  load({ '{0} tool': arTools, '{0} tools': arTools }, 'ar');
  assert.deepEqual(['0 tools', '1 tool', '2 tools', '5 tools', '11 tools', '100 tools'].map(translate), ['لا أدوات', 'أداة واحدة', 'أداتان', '5 أدوات', '11 أداة', '100 أداة']);
  load({ '{0} tools': '{0, plural, one {# outil} other {# outils}}' }, 'fr');
  assert.equal(translate('0 tools'), '0 outil', 'French zero is singular');
});

test('the activity line and version label in Portuguese', () => {
  load(ptText, 'pt');
  assert.equal(translate('1 command'), '1 comando');
  assert.equal(translate('3 searches'), '3 pesquisas');
  assert.equal(translate('Version 2 of 3'), 'Versão 2 de 3');
});

test('a sentence with an element inside is split from its translation', () => {
  load({ 'Ready for a session in {0}?': 'Pronto para uma sessão em {0}?' }, 'pt');
  assert.deepEqual(sentence('Ready for a session in {0}?', 'X'), ['Pronto para uma sessão em ', 'X', '?']);
  load({}, '');
  assert.deepEqual(sentence('Ready for a session in {0}?', 'X'), ['Ready for a session in ', 'X', '?']);
});

test('translated singular chat labels never become plural counts', () => {
  load(ptText, 'pt');
  assert.equal(translate('New chat'), 'Novo chat');
  assert.equal(translate('Novo chat'), null);
  assert.equal(translate('Abrir o chat'), null);
  assert.equal(translate('2 chats'), '2 chats');
});
