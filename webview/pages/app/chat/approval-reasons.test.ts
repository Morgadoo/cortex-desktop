/**
 * The approval card says why it asks: the Decisor's sentence when it raised the ask, and a line
 * about untrusted content when the conversation read some.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { RiskLevel } from '../core/api';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import { KERNEL_REASONS, ON_COMPUTER, TASK_SANDBOX, decisorSentence, reasonLines } from './approval-reasons';

const decisor = (level: RiskLevel) => ({ kind: 'decisor', sources: [], level, detail: 'english from the backend' });

test("a raised ask shows the Decisor's sentence for its level", () => {
  assert.deepEqual(reasonLines({ reason: decisor('hard_to_undo'), untrusted: null }), [{ style: 'risk', text: 'The Decisor asks first: this may be hard to undo.' }]);
  assert.equal(reasonLines({ reason: decisor('destructive') })[0]?.text, 'The Decisor asks first: this may be destructive or irreversible.');
  assert.equal(decisorSentence('beyond'), 'The Decisor asks first: this may go beyond what you asked.');
  // Never the backend's free text: only the fixed, translated sentences.
  assert.equal(decisorSentence(undefined), 'The Decisor asks first: this may go beyond what you asked.');
});

test('a mode card says when the conversation read untrusted content', () => {
  const lines = reasonLines({ reason: decisor('beyond'), untrusted: { kind: 'untrusted_content', sources: ['web', 'mail'] } });
  assert.equal(lines.length, 2);
  assert.equal(lines[1]?.text, 'This chat has read content from web, mail, so the call needs your approval.');
  assert.deepEqual(
    reasonLines({ reason: null, untrusted: { kind: 'untrusted_write', sources: ['shell'] } }).map((l) => l.text),
    ['This chat has read content from shell, so the call needs your approval.']
  );
});

test("the registry's own card keeps its reason, and a card without one says nothing", () => {
  assert.deepEqual(
    reasonLines({ reason: { kind: 'untrusted_content', sources: ['web'] } }).map((l) => l.style),
    ['note']
  );
  assert.deepEqual(reasonLines({ reason: { kind: 'risky', sources: [], detail: 'it deletes something' } }), [{ style: 'risk', text: 'This asks even in the current mode: it deletes something.' }]);
  assert.deepEqual(reasonLines({ reason: null }), []);
});

test("every reason the kernel gives is listed, so the card's sentence is translated whole", () => {
  const source = readFileSync(join(cwd(), 'src-tauri/crates/cortex-kernel/src/approval.rs'), 'utf8');
  const policy = readFileSync(join(cwd(), 'src-tauri/crates/cortex-kernel/src/approval/code_auto.rs'), 'utf8');
  const code = source.slice(0, source.indexOf('#[cfg(test)]')) + policy.split('#[cfg(test)]')[0];
  const said = new Set([...code.matchAll(/"((?:it|this) [^"\\]+)"/g)].map((m) => m[1]!));
  assert.ok(said.size > 15, 'the reasons are found in the kernel');
  assert.deepEqual(
    [...said].filter((r) => !(KERNEL_REASONS as readonly string[]).includes(r)),
    []
  );
  assert.deepEqual(
    KERNEL_REASONS.filter((r) => !said.has(r)),
    []
  );
});

test("a code task's sandboxed command says that one yes covers the task", () => {
  assert.deepEqual(reasonLines({ reason: { kind: 'task', sources: [] } }), [{ style: 'note', text: TASK_SANDBOX }]);
  assert.match(TASK_SANDBOX, /no network/);
});

test('a command on this computer says so whatever else the card says', () => {
  const risky = { kind: 'risky', sources: [], detail: 'it runs as administrator' };
  assert.deepEqual(
    reasonLines({ reason: risky, computer: true, untrusted: { kind: 'untrusted_content', sources: ['web'] } }).map((l) => l.text),
    ['This asks even in the current mode: it runs as administrator.', ON_COMPUTER, 'This chat has read content from web, so the call needs your approval.']
  );
  assert.deepEqual(reasonLines({ reason: null, computer: true }), [{ style: 'risk', text: ON_COMPUTER }]);
  assert.equal(reasonLines({ reason: risky, computer: false }).length, 1);
});
