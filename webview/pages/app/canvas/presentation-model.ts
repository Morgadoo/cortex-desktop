/**
 * How a presentation moves from slide to slide, as plain data (no page needed, so it is
 * unit-tested): which key does what in the full-screen mode, where a move lands, and the labels.
 * `presentation.ts` draws it.
 */

/** A move between slides, or leaving the full-screen mode. */
export type Move = 'next' | 'previous' | 'first' | 'last' | 'leave';

/** The move a key makes while presenting, or null for a key that does nothing. */
export function moveForKey(key: string): Move | null {
  switch (key) {
    case 'ArrowRight':
    case 'ArrowDown':
    case 'PageDown':
    case ' ':
    case 'Enter':
      return 'next';
    case 'ArrowLeft':
    case 'ArrowUp':
    case 'PageUp':
    case 'Backspace':
      return 'previous';
    case 'Home':
      return 'first';
    case 'End':
      return 'last';
    case 'Escape':
      return 'leave';
    default:
      return null;
  }
}

/**
 * The move a key makes in the panel: the arrows and Home/End only, since space, Enter and
 * Backspace there belong to the focused button or the composer.
 */
export function panelMove(key: string): Move | null {
  switch (key) {
    case 'ArrowLeft':
    case 'ArrowRight':
    case 'Home':
    case 'End':
      return moveForKey(key);
    default:
      return null;
  }
}

/** The slide a move lands on, from slide `at` of `count` (indexes from 0); never past either end. */
export function step(at: number, count: number, move: Move): number {
  const last = Math.max(count - 1, 0);
  const to = move === 'next' ? at + 1 : move === 'previous' ? at - 1 : move === 'first' ? 0 : move === 'last' ? last : at;
  return Math.min(Math.max(to, 0), last);
}

/** The panel's label for slide `at` (from 0) of `count`. */
export function slideLabel(at: number, count: number): string {
  return `Slide ${at + 1} of ${count}`;
}

/** The full-screen counter: numbers only. */
export function counter(at: number, count: number): string {
  return `${at + 1} / ${count}`;
}
