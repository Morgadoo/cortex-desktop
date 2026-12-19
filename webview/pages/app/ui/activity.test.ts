/**
 * The activity vocabulary (openspec activity-loaders D2, D4): which loader each state shows, the
 * Loading animation setting (Deriva by default), its options matching the schema the settings
 * dialog is drawn from, and the loops' still frames for reduced and off.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { SETTINGS_SCHEMA } from '../core/generated/settings';
import { type ActivityState, DEFAULT_STYLE, INDICATOR_STYLES, indicatorStyle, loaderFor, SIZE, sizeFor } from './activity';
import { COUNT_AFTER_MS, ease, elapsedText, isMoving, LOADER_KINDS, onEllipse, PERIOD, REST } from './loader';

const STATES = Object.keys(SIZE) as ActivityState[];

test('Deriva shows for every wait by default; speech keeps its bars', () => {
  assert.equal(DEFAULT_STYLE, 'drift');
  for (const state of STATES) assert.equal(loaderFor(state, DEFAULT_STYLE), state === 'audio' ? 'signal' : 'drift', state);
});

test('the animation chosen in the setting shows for every wait but speech', () => {
  for (const kind of LOADER_KINDS) for (const state of STATES) assert.equal(loaderFor(state, kind), state === 'audio' ? 'signal' : kind, `${state} with ${kind}`);
});

test('each place keeps its own size whatever animation is chosen; rows and badges stay small', () => {
  assert.equal(sizeFor('waiting'), 20);
  assert.equal(sizeFor('thinking'), 16);
  assert.equal(sizeFor('tool'), 16);
  assert.equal(sizeFor('task'), 14);
  for (const state of STATES) assert.ok(sizeFor(state) <= 20, state);
});

test('with no page or no choice, the animation is Deriva', () => {
  assert.equal(indicatorStyle(), 'drift');
});

test('Loading animation is a basic Appearance setting offering the five, Deriva first and by default', () => {
  const setting = SETTINGS_SCHEMA.settings.find((s) => s.id === 'loading-animation');
  assert.ok(setting, 'loading-animation is in the schema');
  assert.equal(setting.level, 'basic');
  assert.equal(setting.section, 'appearance');
  assert.ok(setting.value.type === 'choice');
  assert.deepEqual(setting.value.options, [...INDICATOR_STYLES]);
  assert.deepEqual(setting.value.options, ['drift', 'orbit', 'sync', 'matrix', 'sigma']);
  assert.equal(setting.value.default, DEFAULT_STYLE);
});

test('reduced and off still the loops; full and unset run them', () => {
  assert.equal(isMoving('full'), true);
  assert.equal(isMoving(undefined), true);
  assert.equal(isMoving('reduced'), false);
  assert.equal(isMoving('off'), false);
});

test('every loop has a still frame inside its cycle, and all run at much the same pace', () => {
  for (const kind of LOADER_KINDS) {
    assert.ok(REST[kind] >= 0 && REST[kind] < PERIOD[kind], kind);
    assert.ok(PERIOD[kind] >= 1.5 && PERIOD[kind] <= 4, `${kind}: ${PERIOD[kind]} s`);
  }
});

test("the loops ride the mark's ellipse, tilted up to the right, and ease in and out", () => {
  const [x, y] = onEllipse(0, 1);
  assert.ok(x > 0.86 && x < 0.87 && y < -0.49 && y > -0.51, `${x} ${y}`);
  const [, top] = onEllipse(Math.PI / 2, 1);
  assert.ok(Math.abs(top - 0.52 * Math.cos(Math.PI / 6)) < 1e-9);
  assert.equal(ease(0), 0);
  assert.equal(ease(1), 1);
  assert.equal(ease(0.5), 0.5);
  assert.ok(ease(0.1) < 0.1 && ease(0.9) > 0.9);
});

test('a long wait counts in seconds, then minutes, from ten seconds on', () => {
  assert.equal(COUNT_AFTER_MS, 10_000);
  assert.equal(elapsedText(12_400), '12s');
  assert.equal(elapsedText(125_000), '2 min 5s');
  assert.equal(elapsedText(-5), '0s');
});
