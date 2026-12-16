import assert from 'node:assert/strict';
import test from 'node:test';
import { contrast, luminance, over, parseColor, readableOn } from './contrast';

const near = (actual: number, expected: number, tolerance = 0.02) => assert.ok(Math.abs(actual - expected) <= tolerance, `${actual} is not ≈ ${expected}`);

test('hex in its short, long and alpha forms', () => {
  assert.deepEqual(parseColor('#fff'), [1, 1, 1, 1]);
  assert.deepEqual(parseColor('#000000'), [0, 0, 0, 1]);
  near(parseColor('#00000080')![3], 0.5, 0.01);
  assert.equal(parseColor('#12345'), null);
  assert.equal(parseColor('var(--x)'), null);
  assert.equal(parseColor('linear-gradient(red, blue)'), null);
});

test('rgb with commas or spaces, alpha as a number or a percentage', () => {
  assert.deepEqual(parseColor('rgba(255, 255, 255, 0.5)'), [1, 1, 1, 0.5]);
  assert.deepEqual(parseColor('rgb(0 0 0 / 45%)'), [0, 0, 0, 0.45]);
  assert.deepEqual(parseColor('rgb(255, 0, 0)'), [1, 0, 0, 1]);
});

test('oklch white, black and a mid grey', () => {
  const white = parseColor('oklch(1 0 0)')!;
  white.slice(0, 3).forEach((v) => near(v, 1, 0.001));
  parseColor('oklch(0 0 0)')!
    .slice(0, 3)
    .forEach((v) => near(v, 0, 0.001));
  // oklch(0.6 0 0) is about #808080.
  near(parseColor('oklch(0.6 0 0)')![0], 0x80 / 255, 0.01);
});

test('known WCAG ratios', () => {
  near(contrast(parseColor('#000')!, parseColor('#fff')!), 21);
  near(contrast(parseColor('#fff')!, parseColor('#fff')!), 1);
  // The usual borderline grey: just under AA on white.
  near(contrast(parseColor('#777')!, parseColor('#fff')!), 4.48);
  near(luminance(parseColor('#fff')!), 1);
});

test('a translucent colour is laid over the surface under it', () => {
  const half = over(parseColor('rgba(0, 0, 0, 0.5)')!, parseColor('#ffffff')!);
  near(half[0], 0.5, 0.001);
  assert.equal(half[3], 1);
  // A hover tint of 6% white over a dark surface barely moves it.
  near(contrast(parseColor('rgba(255, 255, 255, 0.06)')!, parseColor('#1d1d20')!), 1.1, 0.1);
});

test('readable text on a fill: dark on light accents, white on deep ones, oklch included', () => {
  assert.equal(readableOn('#2dd4bf'), '#111111');
  assert.equal(readableOn('#0f766e'), '#ffffff');
  assert.equal(readableOn('oklch(0.85 0.1 150)'), '#111111');
  assert.equal(readableOn('oklch(0.45 0.15 260)'), '#ffffff');
  // Not a colour: white, as before.
  assert.equal(readableOn('var(--x)'), '#ffffff');
});
