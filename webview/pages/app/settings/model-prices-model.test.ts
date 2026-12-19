/** The price line of Settings → Models → Model prices (agent-computer-ux). */
import assert from 'node:assert/strict';
import test from 'node:test';
import { priceLine } from './model-prices-model';

test('each source says where the price comes from', () => {
  assert.equal(priceLine({ reference: 'openai/claude-sonnet-5-5', source: 'catalog', price: { input: 2, output: 10 } }), 'Catalog price: $2 in, $10 out per million tokens');
  assert.equal(priceLine({ reference: 'x/y', source: 'own', price: { input: 0.5, output: 1.25 } }), 'Your price: $0.50 in, $1.25 out per million tokens');
  assert.match(priceLine({ reference: 'x/z', source: 'unknown', price: null }), /\$15 in, \$75 out/);
});
