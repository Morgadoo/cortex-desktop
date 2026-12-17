import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { AGENT_TEMPLATE_TEXT } from './agent-templates';

test('the list holds exactly the templates’ name, description and instructions from the backend', () => {
  const rust = readFileSync(join(cwd(), 'src-tauri', 'src', 'chat', 'automation', 'agents', 'templates.rs'), 'utf8');
  const calls = rust.split('make(\n').slice(1);
  assert.ok(calls.length >= 9, 'templates.rs has no make( calls');
  // Each call: id, name, avatar, description, instructions, then the tools.
  const shipped = calls.flatMap((call) => {
    const strings = [...call.matchAll(/"((?:[^"\\]|\\.)*)"/g)].map((m) => m[1]!);
    return [strings[1]!, strings[3]!, strings[4]!];
  });
  assert.deepEqual([...AGENT_TEMPLATE_TEXT].sort(), shipped.sort());
});

test('every template string is in every language', () => {
  for (const lang of ['pt', 'es', 'fr', 'de', 'ar']) {
    const table = JSON.parse(readFileSync(join(cwd(), 'src-tauri', 'i18n', `${lang}.json`), 'utf8')) as Record<string, string>;
    for (const text of AGENT_TEMPLATE_TEXT) assert.ok(table[text], `${lang} lacks “${text.slice(0, 40)}”`);
  }
});
