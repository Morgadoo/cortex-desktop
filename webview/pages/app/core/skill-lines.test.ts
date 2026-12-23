import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { skillLine, skillSearchText } from './skill-lines';

test('every built-in skill has a line for people, not its rule for the model', () => {
  const source = readFileSync('src-tauri/src/chat/automation/skills.rs', 'utf8');
  const builtin = source.slice(source.indexOf('const BUILTIN'), source.indexOf('struct SkillState'));
  const names = [...builtin.matchAll(/^\s*\(?"([a-z0-9-]+)",/gm), ...builtin.matchAll(/^\s*\("([a-z0-9-]+)", include_str!/gm)].map((m) => m[1]!);
  assert.ok(names.length >= 20, `the built-in skills are read from the engine: ${names.length}`);
  const rule = 'Use when the user asks.';
  for (const name of new Set(names)) assert.notEqual(skillLine({ name, description: rule, origin: 'builtin' }), rule, name);
});

test("a person's own skill keeps its words, even with a built-in's name", () => {
  assert.equal(skillLine({ name: 'write-email', description: 'My way to write.', origin: 'user' }), 'My way to write.');
  assert.match(skillSearchText({ name: 'write-email', description: 'Use when…', origin: 'builtin' }), /improve an email/);
});
