/** Usage is cumulative, unlike the context window or the budget reserve. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { percentage } from '../core/format';
import { replyCost, chatUsage, contextLabel } from './usage';

test('priced, mixed and unpriced chats use exact cumulative tokens', () => {
  const usage = { inputTokens: 15200, outputTokens: 804, cost: 0.16, estimatedCost: 0, brokenCost: 0, cachedTokens: 500, contextTokens: 5929 };
  assert.equal(chatUsage(usage).cost, '$0.16');
  for (const cost of [0, 0.16]) {
    const total = chatUsage({ ...usage, cost, estimatedCost: 0.16 });
    assert.equal(total.tokens, 16004);
    assert.equal(total.cost, null);
    assert.equal(total.unknown, true);
  }
  assert.equal(chatUsage({ ...usage, cost: 0 }).unknown, false);
});

test('a reply that broke off is counted at its price and marked, unlike a reserve', () => {
  const usage = { inputTokens: 100, outputTokens: 20, cost: 0.3, estimatedCost: 0.1 + 0.2, brokenCost: 0.3, cachedTokens: 0, contextTokens: 0 };
  assert.deepEqual([chatUsage(usage).cost, chatUsage(usage).unknown, chatUsage(usage).broken], ['≈ $0.60', false, true]);
  // With a reserve on top, no figure is a price.
  assert.deepEqual([chatUsage({ ...usage, estimatedCost: 2 }).cost, chatUsage({ ...usage, estimatedCost: 2 }).unknown], [null, true]);
  // The mark goes with the reply that broke off, not with the next one.
  const after = { ...usage, outputTokens: 40, cost: 1.3 };
  assert.deepEqual(replyCost(after, usage), { chatTotal: false, price: '$1.00' });
  assert.equal(replyCost(after).price, '≈ $1.60');
});

test('kernel labels map to whole interface strings', () => {
  assert.equal(contextLabel('Prompt: how to use tools'), 'Tool instructions');
  assert.equal(contextLabel('Prompt: folder names'), 'Names of files');
  assert.equal(contextLabel('Tool results'), 'Tool results');
  assert.equal(contextLabel('Prompt: future section'), 'Other instructions');
});

test('reply prices distinguish totals, increments and unknown prices', () => {
  const before = { inputTokens: 10, outputTokens: 20, cost: 1, estimatedCost: 0, brokenCost: 0, cachedTokens: 0, contextTokens: 0 };
  const after = { ...before, outputTokens: 40, cost: 1.75 };
  assert.deepEqual(replyCost(after, before), { chatTotal: false, price: '$0.75' });
  assert.deepEqual(replyCost(after), { chatTotal: true, price: '$1.75' });
  assert.equal(replyCost({ ...after, estimatedCost: 2 }, before).price, 'Cost unknown');
  assert.match(percentage(1, 8, 'pt'), /12,5/);
  assert.equal(percentage(1, 8, 'en'), '12.5%');
});
