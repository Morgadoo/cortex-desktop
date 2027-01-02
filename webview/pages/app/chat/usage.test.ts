/** Usage is cumulative, unlike the context window or the budget reserve. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { percentage } from '../core/format';
import { chatUsage, contextGroups, fullness, replyCost } from './usage';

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

const slice = (label: string, tokens: number) => ({ label, tokens });
const sum = (list: { tokens: number }[]) => list.reduce((n, p) => n + p.tokens, 0);

test('the groups of a message add up to what was measured, and no part is lost', () => {
  const slices = [slice('Tool results', 30411), slice('Answers', 19800), slice('Prompt: knowledge pages', 2881), slice('Your messages', 2477), slice('Prompt: memories', 1861), slice('Prompt: how to use tools', 451), slice('Tool calls', 3)];
  for (const used of [sum(slices), 90400, 33333, 7, 0]) {
    const groups = contextGroups(slices, used);
    assert.equal(sum(groups), used);
    for (const g of groups) assert.equal(sum(g.parts), g.tokens, g.label);
    assert.equal(groups.flatMap((g) => g.parts).length, slices.length);
    for (const list of [groups, ...groups.map((g) => g.parts)]) assert.ok(list.every((p, i) => !i || list[i - 1]!.tokens >= p.tokens));
  }
  assert.deepEqual(
    contextGroups(slices, sum(slices)).map((g) => [g.label, g.tokens]),
    [
      ['What Cortex looked up and did', 30414],
      ['Replies', 19800],
      ['Files, projects and memories', 4742],
      ['Your messages', 2477],
      ['What Cortex needs to work', 451],
    ]
  );
  assert.deepEqual(contextGroups([], 0), []);
});

test('a part that a later engine adds lands with what Cortex sends by itself', () => {
  for (const label of ['Prompt: future section', 'Something new', 'constructor']) {
    const [group] = contextGroups([slice(label, 12)], 12);
    assert.equal(group!.label, 'What Cortex needs to work');
    assert.deepEqual(group!.parts, [{ label: 'Other instructions', name: label.replace('Prompt: ', ''), tokens: 12 }]);
  }
});

test('how full a chat is, and what comes next, for every kind of size', () => {
  const view = { window: 1000, windowKnown: true, summarizesPast: 600 as number | null, summaryNext: false, measured: 450, slices: [slice('Answers', 300)], summarizedMessages: 0, clearedResults: 0 };
  assert.deepEqual(fullness(view), { used: 450, share: 0.45, estimated: false, next: 'room' });
  assert.equal(fullness({ ...view, measured: 600 }).next, 'room');
  assert.equal(fullness({ ...view, measured: 601, summaryNext: true }).next, 'summary');
  assert.equal(fullness({ ...view, measured: 601, summarizesPast: null }).next, 'stuck');
  assert.equal(fullness({ ...view, measured: 300, summarizesPast: null }).next, 'room');
  // The engine's word counts, also far below 60 %.
  assert.equal(fullness({ ...view, measured: 200, summarizesPast: 190, summaryNext: true }).next, 'summary');
  assert.equal(fullness({ ...view, measured: 5000 }).share, 1);
  assert.deepEqual(fullness({ ...view, measured: 0 }), { used: 300, share: 0.3, estimated: true, next: 'room' });
  assert.deepEqual(fullness({ ...view, window: 0, measured: 0, slices: [] }), { used: 0, share: 0, estimated: true, next: 'room' });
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
