/** Returning home must not keep prompting for connectors. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { offerConnections } from './connect-banner';

test('only the first visible visit with three chats and no connector claims the banner', async () => {
  let value: string | null = null;
  const seen = { get: () => value, set: (v: string | null) => Boolean((value = v)) };
  const visit = (n: number, ready = false, visible = true) =>
    offerConnections(
      seen,
      n,
      async () => ready,
      () => visible
    );
  assert.equal(await visit(2), false);
  assert.equal(await visit(3, true), false);
  assert.equal(await visit(3, false, false), false);
  assert.deepEqual(await Promise.all([visit(3), visit(3)]), [true, false]);
  assert.equal(await visit(4), false);
});
