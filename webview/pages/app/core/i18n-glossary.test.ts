import assert from 'node:assert/strict';
import test from 'node:test';
// The rule `npm run check:i18n` applies with the real glossary (scripts/i18n-glossary.mjs).
import { connectionWords, glossaryProblems, settingKeywords } from '../../../../scripts/i18n-glossary.mjs';
import glossary from '../../../../src-tauri/i18n/glossary.json';

const catalog = ['Delete chat?', 'Search connections…', 'Your routine finished.', 'Sign in again', 'Import sessions'];
const clean = {
  pt: { 'Delete chat?': 'Eliminar chat?', 'Search connections…': 'Pesquisar ligações…', 'Your routine finished.': 'A tua rotina terminou.', 'Sign in again': 'Iniciar sessão de novo', 'Import sessions': 'Importar sessões' },
  es: { 'Delete chat?': '¿Eliminar chat?' },
  fr: { 'Delete chat?': 'Supprimer la discussion ?' },
  de: { 'Delete chat?': 'Chat löschen?' },
  ar: { 'Delete chat?': 'هل تريد حذف المحادثة؟' },
};

test('task labels use plain words and Portuguese addresses the reader as tu', () => {
  for (const label of ['Scope', 'New worktree', 'This runner failed.']) {
    assert.equal(glossaryProblems(glossary, { catalog: [label], translations: {} }).length, 1);
  }
  for (const text of ['Você', 'O seu projeto', 'As suas tarefas', 'A sua rotina', 'Os seus agentes']) {
    assert.equal(glossaryProblems(glossary, { catalog: ['x'], translations: { pt: { x: text } } }).length, 1);
  }
  assert.deepEqual(glossaryProblems(glossary, { catalog: ['Task folder'], translations: { pt: { 'Task folder': 'A pasta da tua tarefa' } } }), []);
  assert.match(glossaryProblems(glossary, { catalog: ['Agents'], translations: { de: { Agents: 'Agents' } } })[0]!, /Agenten/);
});

test('the glossary passes clean strings, sign-in phrasing and listed exceptions', () => {
  assert.deepEqual(glossaryProblems(glossary, { catalog, translations: clean }), []);
});

test('a planted forbidden word fails, naming the word and the replacement', () => {
  const planted = { ...clean, pt: { ...clean.pt, 'Delete chat?': 'Eliminar conversa?' }, de: { 'Delete chat?': 'Unterhaltung löschen?' } };
  const problems = glossaryProblems(glossary, { catalog, translations: planted });
  assert.equal(problems.length, 2);
  assert.match(problems[0]!, /^pt: "Delete chat\?" says “conversa”; the glossary uses “chat”/);
  assert.match(problems[1]!, /^de: .*Unterhaltung/);
  // English is the catalog itself.
  assert.match(glossaryProblems(glossary, { catalog: ['Your scheduled task finished.'], translations: {} })[0]!, /^en: .*scheduled task.*routine/);
});

test('whole words only, accents included, and Arabic inside words', () => {
  const t = (pt: string) => glossaryProblems(glossary, { catalog: ['x'], translations: { pt: { x: pt } } });
  assert.equal(t('Vamos conversar').length, 0);
  assert.equal(t('Conversa por voz').length, 0);
  assert.equal(t('variáveis de ambiente').length, 0);
  assert.equal(t('Notificação no ambiente de trabalho').length, 0);
  assert.equal(t('As tarefas agendadas').length, 1);
  assert.equal(glossaryProblems(glossary, { catalog: ['x'], translations: { ar: { x: 'الدردشة' } } }).length, 1);
});

test('an exception needs a reason, and search keywords are skipped', () => {
  const bad = { ...glossary, exceptions: [{ key: 'x', langs: ['*'], reason: ' ' }] };
  assert.match(glossaryProblems(bad, { catalog: [], translations: {} })[0]!, /has no reason/);
  const skip = settingKeywords('keywords: "chat conversation history",');
  assert.deepEqual(glossaryProblems(glossary, { catalog: ['chat conversation history'], translations: {}, skip }), []);
});

test('the words of each group of Connections are read from their list, and nothing after it', () => {
  const source = "const A = { b: 'no' };\nexport const GROUP_WORDS: Record<G, string> = {\n  apps: 'calendars contacts',\n  'web-search': 'web search',\n};\nconst c = { d: 'no' };";
  assert.deepEqual([...connectionWords(source)], ['calendars contacts', 'web search']);
});
