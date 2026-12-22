import assert from 'node:assert/strict';
import test from 'node:test';
import { fitStill, type ImageDraft, imageIssue, prepareImage } from './fit-image';
import { imageHeader } from './image-header';

const mib = 1024 * 1024;
const bytes = (hex: string) => Uint8Array.from(hex.match(/../g)!, (byte) => Number.parseInt(byte, 16)).buffer;
const source = { width: 3840, height: 2160 };
const image = { mediaType: 'image/png', data: 'AQ==' };

test('preflight recognizes PNG animation before IDAT and rejects unreasonable dimensions and mismatches', () => {
  const png = '89504e470d0a1a0a0000000d49484452';
  const header = `${png}00000f000000087008060000000000000000000000`;
  const chunk = (id: string) => bytes(`${header}${id}00000000`);
  assert.deepEqual(imageHeader(chunk('49444154'), 'image/png'), { ...source, animated: false });
  assert.equal(imageHeader(chunk('6163544c'), 'image/png').animated, true);
  for (const dimensions of ['0000000000000001', '0000800100000001', '0000200000002000']) {
    assert.throws(() => imageHeader(bytes(`${png}${dimensions}${header.slice(48)}4944415400000000`), 'image/png'));
  }
  assert.throws(() => imageHeader(chunk('49444154'), 'image/gif'));
  assert.throws(() => imageHeader(bytes('89504e47'), 'image/png'));
});

test('GIF counts frames, not separator bytes inside data; WebP recognizes all three headers', () => {
  const gif = '47494638396101000100000000';
  const frame = '2c00000000010001000002022c0100';
  assert.equal(imageHeader(bytes(`${gif}${frame}3b`), 'image/gif').animated, false);
  assert.equal(imageHeader(bytes(`${gif}${frame}${frame}3b`), 'image/gif').animated, true);
  assert.throws(() => imageHeader(bytes(`${gif}${frame}`), 'image/gif'));
  const webp = (chunk: string) => imageHeader(bytes(`524946461600000057454250${chunk}`), 'image/webp');
  assert.deepEqual(webp('565038580a00000002000000010000020000'), { width: 2, height: 3, animated: true });
  assert.deepEqual(webp('5650384c050000002f01800000'), { width: 2, height: 3, animated: false });
  assert.deepEqual(webp('565038200a0000000000009d012a02000300'), { width: 2, height: 3, animated: false });
});

test('JPEG skips metadata; portrait scaling uses the oriented bitmap dimensions', async () => {
  const header = imageHeader(bytes('ffd8ffe100040001ffc0000b0808700f0001011100'), 'image/jpeg');
  assert.deepEqual(header, { ...source, animated: false });
  const photo = new Blob(['jpeg'], { type: 'image/jpeg' });
  const result = await fitStill(photo, { width: header.height, height: header.width }, async (w, h, type) => {
    assert.deepEqual([w, h, type], [1440, 2560, 'image/jpeg']);
    return new Blob(['ok'], { type });
  });
  assert.equal(result.size, 2);
});

test('small inputs and compact originals stay unchanged; retries keep alpha and the full aspect ratio', async () => {
  const small = new Blob(['ok'], { type: 'image/webp' });
  assert.equal(await fitStill(small, { width: 100, height: 50 }, async () => assert.fail('encoded small input')), small);
  assert.equal(await fitStill(small, source, async () => new Blob(['more'], { type: 'image/png' })), small);
  const large = new Blob([new Uint8Array(9 * mib)], { type: 'image/webp' });
  const attempts: number[] = [];
  const result = await fitStill(large, source, async (w, h, type) => {
    assert.equal(type, 'image/png');
    assert.ok(Math.abs(w / h - 16 / 9) < 0.002);
    attempts.push(w);
    return new Blob([new Uint8Array((attempts.length === 1 ? 9 : 8) * mib)], { type });
  });
  assert.equal(result.size, 8 * mib);
  assert.equal(attempts[0], 2560);
  assert.ok(attempts[1]! < 2560);
  for (const invalid of [null, new Blob(['bad'], { type: 'image/jpeg' })]) {
    const outcome = await Promise.allSettled([fitStill(large, source, async () => invalid)]);
    assert.equal(outcome[0]?.status, 'rejected');
  }
});

test('pending, failed and removed images cannot be sent or restored by a late completion', async () => {
  const file = new File(['x'], 'image.png');
  const a: ImageDraft = {},
    b: ImageDraft = {},
    c: ImageDraft = {};
  const draft = [a, b, c];
  const order: string[] = [];
  const first = prepareImage(
    file,
    a,
    () => draft.includes(a),
    async () => {
      order.push('first');
      draft.shift();
      return { image, optimized: true };
    }
  );
  const second = prepareImage(
    file,
    b,
    () => true,
    async () => {
      order.push('second');
      throw new Error('decode');
    }
  );
  const third = prepareImage(
    file,
    c,
    () => true,
    async () => {
      order.push('third');
      return { image, optimized: true };
    }
  );
  assert.equal(imageIssue(draft), 'preparing');
  await Promise.all([first, second, third]);
  assert.deepEqual(order, ['first', 'second', 'third']);
  assert.equal(a.image, undefined);
  assert.equal(imageIssue(draft), 'failed');
  assert.deepEqual(draft, [{ imageState: 'failed' }, { imageState: 'optimized', image }]);
  assert.equal(imageIssue(draft.slice(1)), null);
});

test('recent files and extracted frames obey the same six-image and padded byte limits', () => {
  const six = Array.from({ length: 6 }, () => ({ image }));
  assert.equal(imageIssue(six), null);
  assert.equal(imageIssue([...six, { image }]), 'count');
  const data = 'AAAA'.repeat(Math.floor((8 * mib) / 3));
  const check = (end: string) => imageIssue([{ image: { ...image, data: data + end } }]);
  assert.equal(check('AAA='), null);
  assert.equal(check('AAAA'), 'failed');
  assert.equal(imageIssue([{ image: { ...image, mediaType: 'image/svg+xml' } }]), 'failed');
});
