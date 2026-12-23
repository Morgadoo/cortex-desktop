/**
 * An action that did not happen, for a person who may not know the program that failed: our
 * sentence says what did not happen and what to do, and the program's own words stay under
 * Details, with Copy. It is the chat's `error-card`; an action with no place of its own on the
 * screen shows it in a dialog, which stays until it is closed.
 */
import { button, dialogActions } from './ui';
import { h } from './h';
import { icon } from './icons';
import { showCopied } from './motion';
import { modal } from './overlay';

/** What did not happen, and what to do next. */
export interface Failure {
  what: string;
  next: string;
}

/** For a failure that reached the window with a program's words and no action named. */
export const OTHER_FAILURE: Failure = { what: 'Cortex could not finish that', next: 'Look at the details, then try again.' };

/** The backend marks where a program's own words begin (`said` in `chat/toolkit/code.rs`). */
const SAID = /(?:^|\n)\[said:([^\]\n]+)\]\n/;

/** `advice` is the app's own part of the message; `words` are the program's, when there are any. */
export function readFailure(error: unknown): { advice: string; program: string; words: string } {
  const text = String(error).replace(/^Error:\s*/, '');
  const mark = SAID.exec(text);
  if (!mark) return { advice: text, program: '', words: '' };
  // Where two tools failed, the second mark only separates their words.
  const words = text
    .slice(mark.index + mark[0].length)
    .replace(/\n\[said:[^\]\n]+\]\n/g, '\n')
    .trim();
  return { advice: text.slice(0, mark.index).trim(), program: mark[1]!, words };
}

function parts(failure: Failure, error: unknown): HTMLElement[] {
  const { advice, program, words } = readFailure(error);
  const lines: (HTMLElement | null)[] = [advice ? h('div', {}, advice) : null];
  // The app's own refusal says what to do by itself.
  if (words || !advice) lines.push(h('p', { class: 'hint' }, failure.next));
  if (words) {
    const copy = button({ size: 'sm', variant: 'subtle', icon: 'copy', label: 'Copy' });
    copy.addEventListener('click', () => void navigator.clipboard.writeText(words).then(() => showCopied(copy, 14)));
    lines.push(
      h(
        'details',
        { class: 'error-details' },
        h('summary', {}, 'Details'),
        h('p', { class: 'muted small' }, program === 'git' ? 'What Git said:' : 'What the program said:'),
        // Another program's words: never translated, and read from left to right.
        h('div', { class: 'no-translate', dir: 'ltr' }, words),
        copy
      )
    );
  }
  return lines.filter((line): line is HTMLElement => line !== null);
}

/** The card, where the action has a place on the screen. */
export function failureCard(failure: Failure, error: unknown, retry?: () => void): HTMLElement {
  const card: HTMLElement = h('div', { class: 'error-card action-failure', role: 'alert' }, icon('close', 16), h('div', { class: 'grow' }, h('strong', {}, failure.what), ...parts(failure, error)));
  if (retry) {
    const again = () => {
      card.remove();
      retry();
    };
    card.append(h('div', { class: 'error-actions' }, button({ size: 'sm', icon: 'retry', label: 'Retry', onClick: again })));
  }
  return card;
}

/** The dialog, for an action started from a menu or a button with no room beside it. */
export function showFailure(failure: Failure, error: unknown): void {
  void modal((close) => h('div', { class: 'dialog-small action-failure-dialog', role: 'alertdialog' }, h('h2', {}, failure.what), ...parts(failure, error), dialogActions(button({ variant: 'primary', label: 'Close', onClick: close }))));
}
