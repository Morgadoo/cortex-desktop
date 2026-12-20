/** Defaults and explicit agent icon choices. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { agentMark } from './agent-avatar';
test('agent identity uses templates, purpose and explicit choices in order of specificity', () => {
  assert.equal(agentMark({ avatar: '🔎' }), 'glyph:search:blue');
  assert.equal(agentMark({ tools: ['bash'] }), 'glyph:terminal:green');
  assert.equal(agentMark({ avatar: 'glyph:book:orange', tools: ['bash'] }), 'glyph:book:orange');
  assert.equal(agentMark({ avatar: 'glyph:invalid:red' }), 'glyph:sparkle:violet');
  assert.equal(agentMark({ name: 'A' }), 'glyph:sparkle:violet');
});
