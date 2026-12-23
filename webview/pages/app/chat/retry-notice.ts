/**
 * The waiting line while a failed model call is made again: what is wrong in plain words, when
 * Cortex tries again and which attempt it is. The same element stands where the wait already
 * shows (the "Thinking…" line, or the status line between steps), so there is one place to look.
 *
 * A turn with work done waits longer for a service that went away (change `long-outage`): the
 * line then says since when, and what the person can do stands below it as buttons.
 */
import { api } from '../core/api';
import { reported, shown } from '../core/call';
import { timeLabel } from '../core/clock';
import type { Retry } from '../core/state';
import { RETRY_WHY } from '../core/work-state';
import { activityLine } from '../ui/activity';
import { h } from '../ui/h';
import { button } from '../ui/ui';

/** What the person can do meanwhile, under the line. */
export const RETRY_HINT = 'You can wait, or press Stop and try later.';
/** The same in the long wait. */
export const OUTAGE_HINT = 'What is done so far is saved. You can wait, or close Cortex and continue later.';

/** When the next attempt comes, or that it is under way (it can take half a minute to fail). */
export function retryWhen(retry: Retry, now: number): string {
  const seconds = Math.ceil((retry.until - now) / 1000);
  if (retry.since) {
    const since = timeLabel(retry.since);
    const left = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
    return seconds > 0 ? `No answer since ${since}. Next try in ${left}.` : `No answer since ${since}. Trying again…`;
  }
  return seconds > 0 ? `Trying again in ${seconds}s (${retry.attempt} of ${retry.attempts})…` : `Trying again (${retry.attempt} of ${retry.attempts})…`;
}

export class RetryNotice {
  private readonly why = h('span', {});
  private readonly when = h('span', {});
  readonly el: HTMLElement;
  private readonly now: HTMLButtonElement | null = null;
  /** What the person can do, below the line. */
  readonly below: HTMLElement;

  /** `long`: the long wait, whose own times leave no need for how long the reply has run. */
  constructor(
    readonly long: boolean,
    startedAt: number,
    conversationId: string
  ) {
    this.el = activityLine('waiting', [this.why, ' ', this.when], long ? undefined : startedAt);
    this.below = h('div', { class: 'retry-below' }, h('p', { class: 'hint' }, long ? OUTAGE_HINT : RETRY_HINT));
    if (!long) return;
    const ask = (what: () => Promise<unknown>) => () => void reported(what()).catch(shown);
    this.now = button({ label: 'Try now', size: 'sm', onClick: ask(() => api.tryNow(conversationId)) });
    const stop = button({ label: 'Stop', variant: 'subtle', size: 'sm', onClick: ask(() => api.cancel(conversationId)) });
    this.below.append(h('div', { class: 'retry-choices' }, this.now, stop));
  }

  /** Patches the words in place, so the loader does not start over each second. Returns how long until they change again, in ms; 0 when they will not. */
  update(retry: Retry, now: number): number {
    say(this.why, RETRY_WHY[retry.reason]);
    say(this.when, retryWhen(retry, now));
    const left = retry.until - now;
    // Nothing to hurry while the call is under way.
    if (this.now) this.now.disabled = left <= 0;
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
