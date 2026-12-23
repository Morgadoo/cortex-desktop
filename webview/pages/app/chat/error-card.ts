/** The card a failed reply leaves: what happened in one sentence, the error itself under Details. */
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { errorText, providerError } from './error-text';

/** `actions` in one row under the text, the main one first; `copy` goes with the details it copies. */
export function failedCard(error: string, actions: HTMLElement[], copy: HTMLElement | null = null): HTMLElement {
  const said = errorText(error);
  // Under Details: the service's own words for its errors, or the whole error.
  const provider = providerError(error);
  const detail = provider ? provider.detail : said === error ? '' : error;
  return h(
    'div',
    { class: 'error-card' },
    icon('close', 16),
    h(
      'div',
      { class: 'grow' },
      h('strong', {}, 'The reply failed'),
      // One sentence for the person; the raw error (a path, a system code) under Details (C7).
      h('div', {}, said),
      h('p', { class: 'hint' }, 'Continue picks up from the work already done.'),
      detail || copy ? h('details', { class: 'error-details' }, h('summary', {}, 'Details'), detail ? h('div', { class: 'no-translate' }, detail) : null, copy) : null
    ),
    h('div', { class: 'error-actions' }, ...actions)
  );
}
