/**
 * The pace at which a streaming answer is shown (openspec motion-and-streaming D4). The text
 * received and the text shown are kept apart: each piece of text is shown by its arrival time
 * plus a short lag, spread over the frames until then, so a burst from a cloud model flows word
 * by word instead of landing at once, and a local model's single tokens gather into words.
 *
 * Pure: the clock is passed in, so the tests drive it with a fake one.
 */
import type { Motion } from '../ui/motion';

/** The lag behind arrival, and how far bursts far apart may stretch it: with a frame on top, no word is ever more than 250 ms late. */
const LAG_MS = 150;
const MAX_LAG_MS = 225;
/** When the stream has ended, what is left shows within this. */
const DRAIN_MS = 120;
/** Further behind than this (a hidden window, a pasted answer): everything shows at once. */
const JUMP_CHARS = 2000;
/** A run this long without a space or a line end is shown by characters (Chinese, a long URL). */
const MAX_WORD = 24;
const MAX_LINE = 200;
/** One frame at 60 Hz: the step of the first frame after a quiet spell. */
const FRAME_MS = 16;
/** A frame's time step is capped, so a long pause does not count as time to catch up in. */
const MAX_STEP_MS = 64;
/** A word the stream cut in two waits this long for its end before its first part shows anyway. */
const CUT_WORD_MS = 500;

interface Arrival {
  /** The text's length once this piece arrived. */
  end: number;
  at: number;
}

export interface PaceOptions {
  /** The stream has ended: drain what is left. */
  done: boolean;
  motion: Motion;
  /** Inside an open code fence: reveal whole lines, not words. */
  lines?: boolean;
}

export class RevealPacer {
  private shown = 0;
  private received = 0;
  private arrivals: Arrival[] = [];
  private last = -1;
  private lastArrival = -1;
  /** A running average of the time between arrivals, which sets the lag. */
  private gap = 0;
  private doneAt = -1;

  /** `seen` characters were on screen before: they show at once. */
  constructor(seen = 0) {
    this.shown = seen;
    this.received = seen;
  }

  /** How many characters of `text` to show at `now` (ms). Call once a frame. */
  next(text: string, now: number, options: PaceOptions): number {
    const length = text.length;
    if (length < this.shown) {
      // The text was replaced (a retry, an edit): start from what is there.
      this.shown = Math.min(this.shown, length);
      this.arrivals = [];
    }
    // Everything was shown: no frame ran since, so the time until now is not time to catch up in.
    const idle = this.shown >= this.received;
    if (length > this.received) {
      // Kept apart from `arrivals`, which forgets what was shown.
      const previous = this.lastArrival;
      if (previous >= 0) this.gap = this.gap ? this.gap * 0.8 + (now - previous) * 0.2 : now - previous;
      this.lastArrival = now;
      this.arrivals.push({ end: length, at: now });
      this.received = length;
    }
    if (options.done && this.doneAt < 0) this.doneAt = now;
    const step = this.last < 0 || idle ? FRAME_MS : Math.min(MAX_STEP_MS, Math.max(0, now - this.last));
    this.last = now;
    if (options.motion === 'off' || length - this.shown > JUMP_CHARS) return this.showAll(length);
    while (this.arrivals.length && this.arrivals[0]!.end <= this.shown) this.arrivals.shift();
    const backlog = length - this.shown;
    if (backlog <= 0) return this.shown;
    const lag = this.lag();
    // Whatever is past its deadline shows now: the bound on how late any word can be.
    let floor = this.shown;
    for (const a of this.arrivals) if (a.at + lag <= now) floor = Math.max(floor, a.end);
    // Except the start of a word whose end has not arrived (an Arabic letter would show unjoined),
    // for a short while.
    if (this.doneAt < 0 && this.behind(now) < CUT_WORD_MS) floor = wholeWords(text, this.shown, floor, options.lines === true);
    // The rest spreads evenly until the newest piece's deadline (or the drain's end).
    const newest = this.arrivals[this.arrivals.length - 1];
    let until = newest ? newest.at + lag - now : 0;
    if (this.doneAt >= 0) until = Math.min(until, this.doneAt + DRAIN_MS - now);
    const want = until <= step ? length : this.shown + Math.ceil((backlog * step) / until);
    let target = Math.max(floor, Math.min(length, want));
    if (target < length || this.doneAt < 0) target = Math.max(floor, snap(text, this.shown, target, options.lines === true, this.doneAt >= 0));
    this.shown = target;
    return target;
  }

  /** Whether some of `text` is still to show: the view asks for another frame. */
  pending(text: string): boolean {
    return this.shown < text.length;
  }

  /** How long the oldest piece not yet shown has waited, at `now`: 0 when all is shown. */
  behind(now: number): number {
    const oldest = this.arrivals.find((a) => a.end > this.shown);
    return oldest ? Math.max(0, now - oldest.at) : 0;
  }

  /** 150 ms, stretched towards 250 ms when pieces arrive far apart, so bursts still flow. */
  private lag(): number {
    return Math.min(MAX_LAG_MS, Math.max(LAG_MS, this.gap * 0.8));
  }

  private showAll(length: number): number {
    this.shown = length;
    this.arrivals = [];
    return length;
  }
}

/** What ends a word, or a line in code. */
const breaks = (lines: boolean) => (lines ? (c: string) => c === '\n' : (c: string) => c === ' ' || c === '\n' || c === '\t');

/** `floor` moved back to the end of the last whole word (line in code) when it cuts one. */
function wholeWords(text: string, shown: number, floor: number, lines: boolean): number {
  const isBreak = breaks(lines);
  if (floor <= shown || isBreak(text[floor - 1]!) || (floor < text.length && isBreak(text[floor]!))) return floor;
  for (let i = floor - 1; i > shown; i--) if (isBreak(text[i - 1]!)) return i;
  return floor - shown > (lines ? MAX_LINE : MAX_WORD) ? floor : shown;
}

/**
 * `target` moved to the end of the word it falls in (the end of its line in code), so a word is
 * never shown half. When that word has not fully arrived, back to the last whole word, unless
 * the run is too long to wait for or the stream has ended.
 */
function snap(text: string, shown: number, target: number, lines: boolean, done: boolean): number {
  const isBreak = breaks(lines);
  if (target > shown && isBreak(text[target - 1]!)) return target;
  for (let i = target; i < text.length; i++) if (isBreak(text[i]!)) return i + 1;
  // The stream has ended, so the last word is whole.
  if (done) return text.length;
  // The word (or line) is still arriving: the whole words before it, if any.
  for (let i = target - 1; i > shown; i--) if (isBreak(text[i - 1]!)) return i;
  // Everything not shown is one run: too long to wait for, it goes by characters.
  return text.length - shown > (lines ? MAX_LINE : MAX_WORD) ? target : shown;
}
