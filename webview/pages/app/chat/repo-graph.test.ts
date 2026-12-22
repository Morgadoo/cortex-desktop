/** Search covers all reference fields and caps the rendered list. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { matches, reference } from './repo-graph';

test('repository matches preserve order and only selected metadata becomes draft text', () => {
  const cart = { path: 'src/cart.ts', symbols: ['Subtotal'], imports: ['./money'] };
  const files = [cart, { path: 'README.md', symbols: [], imports: [] }];
  for (const q of [' CART ', 'subTotal', 'money']) assert.deepEqual(matches(files, q), [cart]);
  assert.deepEqual(matches(files, 'missing'), []);
  assert.equal(matches(Array(50).fill(cart), '').length, 30);
  assert.equal(reference(cart), 'src/cart.ts · Subtotal · → ./money');
});
