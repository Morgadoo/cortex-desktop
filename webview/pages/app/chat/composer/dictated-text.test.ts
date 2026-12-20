/** Native textarea offsets are UTF-16 indices, including for edits around a guess. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { dictatedText } from './dictated-text';

function editor(value: string, caret: number) {
  const box = {
    value,
    selectionStart: caret,
    selectionEnd: caret,
    setRangeText(text: string, start: number, end: number, mode: string) {
      this.value = this.value.slice(0, start) + text + this.value.slice(end);
      if (mode === 'end') this.selectionStart = this.selectionEnd = start + text.length;
      else if (this.selectionStart > end) this.selectionStart = this.selectionEnd += text.length - (end - start);
    },
  };
  const draft = dictatedText(box as HTMLTextAreaElement);
  function type(offset: number, text: string) {
    box.setRangeText(text, offset, offset, 'end');
    draft.edited();
  }
  return { box, type, replace: draft.replace, commit: draft.commit };
}

test('successive corrections and the final pass replace only the guess in the middle', () => {
  const { box, replace } = editor('Bom dia!', 3);
  replace('muto');
  assert.equal(box.value, 'Bom muto dia!');
  replace('muito');
  replace('muitíssimo');
  assert.equal(box.value, 'Bom muitíssimo dia!');
  assert.equal(box.selectionStart, 'Bom muitíssimo'.length);
});

test('typing on both sides survives a correction and Escape, including inserted spaces', () => {
  const { box, type, replace } = editor('A B', 2);
  type(0, '🙂');
  replace('sol');
  type(box.value.length, '!');
  type(0, 'Olá ');
  replace('som');
  assert.equal(box.value, 'Olá 🙂A som B!');
  replace('');
  assert.equal(box.value, 'Olá 🙂A B!');
});

test('a repeated word typed after a guess is independent of it', () => {
  const { box, type, replace } = editor('teste', 5);
  replace('teste');
  type(box.value.length, ' teste');
  replace('teste de som');
  assert.equal(box.value, 'teste teste de som teste');
  replace('');
  assert.equal(box.value, 'teste teste');
});

test('typing exactly at the start of the guess stays before it', () => {
  const { box, type, replace } = editor('', 0);
  replace('som');
  type(0, 'teste de ');
  replace('voz');
  assert.equal(box.value, 'teste de voz');
  replace('');
  assert.equal(box.value, 'teste de ');
});

test('a final-only engine inserts at the initial caret, preserving punctuation and newlines', () => {
  const { box, replace } = editor('Olá\n!', 4);
  replace(' mundo ');
  assert.equal(box.value, 'Olá\nmundo!');
});

test('Escape keeps committed repetitions and edits around the open phrase', () => {
  const { box, type, replace, commit } = editor('a!', 1);
  commit('sim');
  type(0, '🙂');
  commit('sim');
  replace('fim');
  replace('');
  assert.equal(box.value, '🙂a sim sim!');
});
