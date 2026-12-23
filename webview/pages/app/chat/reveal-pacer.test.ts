import assert from 'node:assert/strict';
import test from 'node:test';
import { perfCorpus } from '../core/perf-corpus';
import { RevealPacer } from './reveal-pacer';

const FRAME = 1000 / 60;

/** Pieces of `text` and the time each arrives. */
type Schedule = { at: number; piece: string }[];

/** `tps` tokens a second, about four characters each, as a model sends them. */
function steady(text: string, tps: number): Schedule {
  const out: Schedule = [];
  for (let i = 0, n = 0; i < text.length; i += 4, n++) out.push({ at: (n * 1000) / tps, piece: text.slice(i, i + 4) });
  return out;
}

/** A cloud provider's bursts: `size` characters every `every` ms. */
function bursts(text: string, size: number, every: number): Schedule {
  const out: Schedule = [];
  for (let i = 0, n = 0; i < text.length; i += size, n++) out.push({ at: n * every, piece: text.slice(i, i + size) });
  return out;
}

interface Run {
  /** Per character: from the frame that had its whole word (its line in code) to the frame that showed it, ms. */
  lags: number[];
  /** From the stream's end to the last character shown, ms. */
  drain: number;
  /** The longest time with a whole word waiting and nothing new shown, after `from` ms. */
  stall: (from: number) => number;
  /** Every count shown, in order. */
  shown: number[];
}

/** Drives a pacer frame by frame with a fake clock, as the live turn does. */
function run(schedule: Schedule, options: { lines?: boolean; motion?: 'full' | 'reduced' | 'off' } = {}): Run {
  const pacer = new RevealPacer();
  const seen: number[] = [];
  const shownAt: number[] = [];
  const shownLog: number[] = [];
  const progress: { at: number; waiting: boolean; moved: boolean }[] = [];
  const end = schedule[schedule.length - 1]!.at;
  let text = '';
  let k = 0;
  let shown = 0;
  let drained = -1;
  for (let now = 0; now < end + 2000; now += FRAME) {
    while (k < schedule.length && schedule[k]!.at <= now) text += schedule[k++]!.piece;
    while (seen.length < text.length) seen.push(now);
    const done = k === schedule.length;
    const n = pacer.next(text, now, { done, motion: options.motion ?? 'full', lines: options.lines });
    assert.ok(n >= shown, 'what is shown never goes back');
    for (let i = shown; i < n; i++) shownAt.push(now);
    // Waiting: a whole word has arrived and is not shown (a word still arriving is the model's pause).
    progress.push({ at: now, waiting: /\s/.test(text.slice(shown)), moved: n > shown });
    shown = n;
    shownLog.push(n);
    if (done && n === text.length && drained < 0) drained = now - end;
  }
  const stall = (from: number) => {
    let longest = 0;
    let since = -1;
    for (const p of progress) {
      if (p.at < from) continue;
      if (p.moved || !p.waiting) since = -1;
      else if (since < 0) since = p.at;
      else longest = Math.max(longest, p.at - since);
    }
    return longest;
  };
  // A word is complete when the space after it arrives; a long run without one goes by characters.
  const isBreak = options.lines ? (c: string) => c === '\n' : (c: string) => /\s/.test(c);
  const whole = (i: number) => {
    for (let j = i; j < Math.min(text.length, i + (options.lines ? 200 : 24)); j++) if (isBreak(text[j]!)) return seen[j]!;
    return i + 24 >= text.length ? seen[text.length - 1]! : seen[i]!;
  };
  const lags = shownAt.map((at, i) => Math.max(0, at - whole(i)));
  return { lags, drain: drained, stall, shown: shownLog };
}

const PROSE = perfCorpus(4000)
  .replace(/```[\s\S]*?```\n\n/g, '')
  .slice(0, 3000);

for (const tps of [30, 80, 200]) {
  test(`at ${tps} tokens a second no word waits more than 250 ms, the stream flows and drains within 150 ms`, () => {
    const r = run(steady(PROSE, tps));
    assert.ok(Math.max(...r.lags) <= 250, `the longest lag was ${Math.max(...r.lags)} ms`);
    assert.ok(r.drain >= 0 && r.drain <= 150, `drained in ${r.drain} ms`);
    // Steady arrivals show steadily: never 100 ms with text waiting and nothing new.
    assert.ok(r.stall(300) <= 100, `stalled ${r.stall(300)} ms`);
  });
}

test('at 30 tokens a second the text keeps pace with the model, a word or two at a time', () => {
  const r = run(steady(PROSE, 30));
  const lags = [...r.lags].sort((a, b) => a - b);
  // Behind by about the 150 ms buffer, not more.
  assert.ok(lags[Math.floor(lags.length / 2)]! <= 200, `median lag ${lags[Math.floor(lags.length / 2)]} ms`);
  // Each 100 ms shows a few characters, not a whole burst.
  const steps = r.shown.map((n, i) => n - (r.shown[i - 6] ?? 0)).slice(30, 300);
  assert.ok(Math.max(...steps) <= 40, `${Math.max(...steps)} characters in 100 ms`);
});

test('bursts of 100 characters every 300 ms spread over the frames that follow', () => {
  const r = run(bursts(PROSE, 100, 300));
  assert.ok(Math.max(...r.lags) <= 250, `the longest lag was ${Math.max(...r.lags)} ms`);
  assert.ok(r.drain >= 0 && r.drain <= 150, `drained in ${r.drain} ms`);
  // A burst is not shown in one frame: the largest single step is a fraction of it.
  const steps = r.shown.map((n, i) => n - (r.shown[i - 1] ?? 0));
  assert.ok(Math.max(...steps) < 50, `a frame showed ${Math.max(...steps)} characters`);
  // Once the pace has adapted, the pause between bursts is short.
  assert.ok(r.stall(900) <= 100, `stalled ${r.stall(900)} ms`);
});

test('a burst after a quiet spell starts with the share of one frame, not a jump', () => {
  // The view asks for no frame while everything is shown, so the next call comes much later.
  const pacer = new RevealPacer();
  let text = 'word '.repeat(20);
  for (let now = 0; now < 1000; now += FRAME) pacer.next(text, now, { done: false, motion: 'full' });
  const before = pacer.next(text, 1000, { done: false, motion: 'full' });
  assert.equal(before, text.length);
  text += 'word '.repeat(160);
  const first = pacer.next(text, 2500, { done: false, motion: 'full' }) - before;
  // Bursts far apart stretch the spread to 225 ms: one frame of it (800 × 16 / 225) and the rest
  // of a word. Counting the quiet spell as a frame made it 230.
  assert.ok(first <= 65, `the first frame showed ${first} characters`);
});

test('words are shown whole while the stream runs', () => {
  const text = 'alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau';
  const r = run(steady(text, 30));
  const end = text.length;
  for (const n of r.shown) if (n > 0 && n < end) assert.match(text.slice(n - 1, n + 1), /^ \S$|^\S $|^ $/, `cut at ${n}: "${text.slice(0, n)}"`);
});

test('a word the stream cuts in two waits for its end, for a while', () => {
  const pacer = new RevealPacer();
  const first = 'يعمل القطار بالطاقة ويقلل ا';
  const shownAt = (now: number, text: string) => pacer.next(text, now, { done: false, motion: 'full' });
  for (let now = 0; now < 400; now += FRAME) assert.ok(!/ ا$/.test(first.slice(0, shownAt(now, first))), 'half a word shown');
  assert.equal(shownAt(400, first), first.length - 1, 'the whole words before it show');
  // The model stops in the middle of the word: after a short while its first part shows anyway.
  let n = 0;
  for (let now = 400; now < 800; now += FRAME) n = shownAt(now, first);
  assert.equal(n, first.length);
});

test('in code, whole lines', () => {
  const code = Array.from({ length: 30 }, (_, i) => `    let value${i} = compute(${i}) + offset;\n`).join('');
  const r = run(steady(code, 80), { lines: true });
  for (const n of r.shown) if (n > 0 && n < code.length) assert.equal(code[n - 1], '\n', `cut inside a line at ${n}`);
  assert.ok(Math.max(...r.lags) <= 250);
});

test('a long run without spaces is shown by characters, not held back', () => {
  const text = '这是一个没有空格的很长的中文句子，用来检查逐字显示是否正常工作而不会一直等待空格出现。'.repeat(4);
  const r = run(steady(text, 30));
  assert.ok(Math.max(...r.lags) <= 250, `the longest lag was ${Math.max(...r.lags)} ms`);
});

test('Animations off shows the text as it arrives', () => {
  const r = run(bursts(PROSE, 100, 300), { motion: 'off' });
  assert.equal(Math.max(...r.lags), 0);
});

test('far behind (a hidden window, a pasted answer) everything shows at once', () => {
  const pacer = new RevealPacer();
  const text = 'word '.repeat(1000);
  assert.equal(pacer.next(text, 0, { done: false, motion: 'full' }), text.length);
  assert.equal(pacer.pending(text), false);
});

test('a replaced text starts again from what is there', () => {
  const pacer = new RevealPacer();
  let now = 0;
  for (; now < 1000; now += FRAME) pacer.next('first answer here ', now, { done: true, motion: 'full' });
  const n = pacer.next('new', now, { done: false, motion: 'full' });
  assert.ok(n <= 3);
});

test('how long the oldest waiting text has waited', () => {
  const pacer = new RevealPacer();
  pacer.next('one two three four five six seven eight', 0, { done: false, motion: 'full' });
  assert.ok(pacer.behind(100) > 0);
  for (let now = 0; now < 600; now += FRAME) pacer.next('one two three four five six seven eight', now, { done: true, motion: 'full' });
  assert.equal(pacer.behind(600), 0);
});

test('words that were on screen before show at once, and only new ones at their pace', () => {
  const before = 'What was said before the chat was left. ';
  const pacer = new RevealPacer(before.length);
  assert.equal(pacer.next(before, 0, { done: false, motion: 'full' }), before.length);
  const more = `${before}And what comes after it, word by word.`;
  const shown = pacer.next(more, FRAME, { done: false, motion: 'full' });
  assert.ok(shown >= before.length && shown < more.length, String(shown));
});
