import assert from 'node:assert/strict';
import test from 'node:test';
import { capturesMouse, sandboxFlags } from './frame-sandbox';

test('an app made in Cortex may capture the mouse, and nothing more than before', () => {
  assert.equal(sandboxFlags('app'), 'allow-scripts allow-forms allow-modals allow-pointer-lock');
});

test("a server's interface may not capture the mouse", () => {
  assert.equal(sandboxFlags('view'), 'allow-scripts allow-forms allow-modals');
});

test('the way out is shown only beside apps that ask for the mouse', () => {
  assert.equal(capturesMouse('canvas.onclick = () => canvas.requestPointerLock()'), true);
  assert.equal(capturesMouse('<button>Tip</button>'), false);
});
