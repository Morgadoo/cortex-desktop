/**
 * The waiting line while a failed model call is made again: what is wrong in plain words, when
 * Cortex tries again and which attempt it is. The same element stands where the wait already
 * shows (the "Thinking…" line, or the status line between steps), so there is one place to look.
 */
import type { Retry } from '../core/state';
import { RETRY_WHY } from '../core/work-state';
import { activityLine } from '../ui/activity';
import { h } from '../ui/h';

/** What the person can do meanwhile, under the line. */
export const RETRY_HINT = 'You can wait, or press Stop and try later.';

/** When the next attempt comes, or that it is under way (it can take half a minute to fail). */
export function retryWhen(retry: Retry, now: number): string {
  const seconds = Math.ceil((retry.until - now) / 1000);
  return seconds > 0 ? `Trying again in ${seconds}s (${retry.attempt} of ${retry.attempts})…` : `Trying again (${retry.attempt} of ${retry.attempts})…`;
}

export class RetryNotice {
  private readonly why = h('span', {});
  private readonly when = h('span', {});
  readonly el: HTMLElement;

  constructor(startedAt: number) {
    this.el = activityLine('waiting', [this.why, ' ', this.when], startedAt);
  }

  /** Patches the words in place, so the loader does not start over each second. Returns how long until they change again, in ms; 0 when they will not. */
  update(retry: Retry, now: number): number {
    say(this.why, RETRY_WHY[retry.reason]);
    say(this.when, retryWhen(retry, now));
    const left = retry.until - now;
    return left > 0 ? left % 1000 || 1000 : 0;
  }
}

/** The English last written, not what the page shows: a translation may have replaced it. */
const said = new WeakMap<HTMLElement, string>();

function say(el: HTMLElement, text: string) {
  if (said.get(el) === text) return;
  said.set(el, text);
  el.textContent = text;
}
