import assert from 'node:assert/strict';
import test from 'node:test';
import { machineActions, machineNote, MACHINE_STATE, nameList, refusalText, stepLine } from './agent-machine-model';

test('each state offers the actions that fit it', () => {
  assert.deepEqual(machineActions({ state: 'none' }), ['create']);
  assert.deepEqual(machineActions({ state: 'stopped' }), ['start', 'destroy']);
  assert.deepEqual(machineActions({ state: 'running' }), ['stop', 'destroy']);
  assert.deepEqual(machineActions({ state: 'error', message: 'x' }), ['start', 'destroy']);
  assert.deepEqual(machineActions({ state: 'building' }), []);
  assert.deepEqual(machineActions({ state: 'unavailable' }), []);
  assert.equal(MACHINE_STATE.running.label, 'Running');
  assert.equal(machineNote({ state: 'error', message: 'Podman failed.' }), 'Podman failed.');
});

test('the refusal names the agents whose machines run', () => {
  assert.equal(refusalText(['Ana', 'Bruno'], 'en'), 'Only two machines can run at once, and Ana and Bruno are running. Stop one to start this one.');
  // The language's own list (the webview has every locale; Node here may not, so English only).
  assert.equal(nameList(['Ana', 'Bruno', 'Carla'], 'en'), 'Ana, Bruno, and Carla');
  assert.equal(nameList(['Ana', 'Bruno'], 'not a language!'), 'Ana, Bruno');
});

test('a build step is one line', () => {
  assert.equal(stepLine({ kind: 'step', step: 2, total: 9, instruction: 'RUN dnf install' }), 'Step 2 of 9: RUN dnf install');
  assert.equal(stepLine({ kind: 'finished', status: { state: 'ready' } }), '');
});
