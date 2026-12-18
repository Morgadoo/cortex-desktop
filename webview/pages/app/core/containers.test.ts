import assert from 'node:assert/strict';
import test from 'node:test';
import type { ContainersStatus } from './generated/ipc';
import { engineLine, facts, NEXT_STEP, STATE } from './containers';

const ready: ContainersStatus = {
  state: 'ready',
  engine: 'podman',
  version: '6.2.1',
  rootless: true,
  via: 'socket',
  socket: '/run/user/1000/podman/podman.sock',
  next: 'verify',
  os: 'linux',
  preference: 'auto',
};

test('Podman ready shows its version, rootless and the socket, and only Verify', () => {
  assert.equal(engineLine(ready), 'Podman 6.2.1');
  assert.equal(STATE[ready.state].label, 'Ready');
  assert.deepEqual(facts(ready), [
    ['Rootless', 'Yes'],
    ['Reached through', 'Its socket'],
    ['Socket', '/run/user/1000/podman/podman.sock'],
  ]);
  assert.equal(NEXT_STEP[ready.next].command, undefined);
  // Simple mode: no rootless, no socket path (UX audit M3).
  assert.deepEqual(facts(ready, false), []);
});

test('nothing installed names no engine and says how to install', () => {
  const none: ContainersStatus = { ...ready, state: 'notInstalled', engine: null, version: null, rootless: null, via: null, socket: null, next: 'installLinux' };
  assert.equal(engineLine(none), 'No container engine found');
  assert.deepEqual(facts(none), []);
  assert.match(NEXT_STEP[none.next].text, /dnf install podman/);
  assert.match(NEXT_STEP.flatpakAccess.command ?? '', /xdg-run\/podman/);
});

test('a stopped Docker shows its client version and how to start it', () => {
  const stopped: ContainersStatus = { ...ready, state: 'notRunning', engine: 'docker', version: '27.4.1', rootless: null, via: 'cli', socket: null, next: 'startDockerService' };
  assert.equal(engineLine(stopped), 'Docker 27.4.1');
  assert.equal(STATE[stopped.state].tone, 'warning');
  assert.deepEqual(facts(stopped), [['Reached through', 'Its command']]);
  assert.equal(NEXT_STEP[stopped.next].command, 'sudo systemctl start docker');
});
