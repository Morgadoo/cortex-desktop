import assert from 'node:assert/strict';
import test from 'node:test';
import { PRESETS, entryErrorText, modeNote, modesOffered, presetsOffered } from './agent-machine-network-model';

test('open internet is offered only with advanced options or once chosen', () => {
  assert.deepEqual(modesOffered('approved', false), ['none', 'approved']);
  assert.deepEqual(modesOffered('none', false), ['none', 'approved']);
  assert.deepEqual(modesOffered('approved', true), ['none', 'approved', 'open']);
  assert.deepEqual(modesOffered('open', false), ['none', 'approved', 'open']);
});

test('presets are offered until their domains are all on the list', () => {
  assert.deepEqual(presetsOffered([]), PRESETS);
  const search = PRESETS.find((p) => p.id === 'search');
  assert.ok(search);
  assert.ok(search.entries.includes('duckduckgo.com'));
  assert.ok(!presetsOffered(search.entries).some((p) => p.id === 'search'));
  assert.ok(presetsOffered(['duckduckgo.com']).some((p) => p.id === 'search'));
});

test('no preset is a site where anyone can publish', () => {
  const all = PRESETS.flatMap((p) => p.entries).join(' ');
  for (const broad of ['github', 'gitlab', 'pastebin', 'google']) assert.ok(!all.includes(broad), broad);
});

test('each mode and each refusal says what it means', () => {
  assert.match(modeNote('approved', 0), /Nothing is approved yet/);
  assert.match(modeNote('approved', 2), /asks you first/);
  assert.match(modeNote('open', 0), /Not recommended/);
  assert.match(modeNote('none', 0), /next time the machine starts/);
  assert.match(entryErrorText('address'), /not an IP address/);
});
