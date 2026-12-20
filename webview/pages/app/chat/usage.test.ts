/** Usage is cumulative, unlike the context window or the budget reserve. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { chatUsage, contextLabel } from './usage';

test('priced, mixed and unpriced chats use exact cumulative tokens', () => {
  const usage = { inputTokens: 15200, outputTokens: 804, cost: 0.16, estimatedCost: 0, cachedTokens: 500, contextTokens: 5929 };
  assert.equal(chatUsage(usage).cost, '$0.16');
  for (const cost of [0, 0.16]) {
    const total = chatUsage({ ...usage, cost, estimatedCost: 0.16 });
    assert.equal(total.tokens, 16004);
    assert.equal(total.cost, null);
    assert.equal(total.unknown, true);
  }
  assert.equal(chatUsage({ ...usage, cost: 0 }).unknown, false);
});

test('kernel labels map to whole interface strings', () => {
  assert.equal(contextLabel('Prompt: how to use tools'), 'Tool instructions');
  assert.equal(contextLabel('Tool results'), 'Tool results');
  assert.equal(contextLabel('Prompt: future section'), 'Other instructions');
});
