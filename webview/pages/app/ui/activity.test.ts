/**
 * The activity vocabulary (openspec activity-loaders D2, D4): which loader each state shows, the
 * Indicator style setting that puts one kind everywhere, and the setting's options matching the
 * schema the settings dialog is drawn from.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { SETTINGS_SCHEMA } from '../core/generated/settings';
import { type ActivityState, AUTOMATIC, INDICATOR_STYLES, indicatorStyle, loaderFor, sizeFor } from './activity';
import { COUNT_AFTER_MS, elapsedText, LOADER_KINDS, sigmaDetail } from './loader';

const STATES = Object.keys(AUTOMATIC) as ActivityState[];

test('Automático gives each state the loader that fits it', () => {
  assert.equal(loaderFor('waiting', 'auto'), 'sigma');
  assert.equal(loaderFor('thinking', 'auto'), 'glyph');
  assert.equal(loaderFor('tool', 'auto'), 'orbit');
  assert.equal(loaderFor('task', 'auto'), 'pulse');
  assert.equal(loaderFor('loading', 'auto'), 'pulse');
  assert.equal(loaderFor('machine', 'auto'), 'halo');
  assert.equal(loaderFor('audio', 'auto'), 'signal');
});

test('one kind chosen in the setting shows for every state', () => {
  for (const kind of LOADER_KINDS) for (const state of STATES) assert.equal(loaderFor(state, kind), kind, `${state} with ${kind}`);
});

test('a single kind keeps each line its own size; only the Sigma keeps the large wait', () => {
  assert.equal(sizeFor('waiting', 'auto'), 32);
  assert.equal(sizeFor('waiting', 'sigma'), 32);
  assert.equal(sizeFor('waiting', 'pulse'), 16);
  assert.equal(sizeFor('task', 'sigma'), AUTOMATIC.task.size);
  for (const state of STATES) assert.ok(sizeFor(state, 'glyph') <= 16, state);
});

test('with no page or no choice, the style is Automático', () => {
  assert.equal(indicatorStyle(), 'auto');
});

test('the setting offers exactly the styles the window knows, Automático first and by default', () => {
  const setting = SETTINGS_SCHEMA.settings.find((s) => s.id === 'indicator-style');
  assert.ok(setting, 'indicator-style is in the schema');
  assert.equal(setting.level, 'advanced');
  assert.ok(setting.value.type === 'choice');
  assert.deepEqual(setting.value.options, [...INDICATOR_STYLES]);
  assert.equal(setting.value.default, 'auto');
});

test('the Sigma mark drops detail as it shrinks', () => {
  assert.equal(sigmaDetail(16), 'mark');
  assert.equal(sigmaDetail(20), 'mark');
  assert.equal(sigmaDetail(28), 'medium');
  assert.equal(sigmaDetail(48), 'medium');
  assert.equal(sigmaDetail(128), 'full');
});

test('a long wait counts in seconds, then minutes, from ten seconds on', () => {
  assert.equal(COUNT_AFTER_MS, 10_000);
  assert.equal(elapsedText(12_400), '12s');
  assert.equal(elapsedText(125_000), '2 min 5s');
  assert.equal(elapsedText(-5), '0s');
});
