/**
 * A library's search self-test (R9.16): each heading of its documents asks for its own section,
 * and the result says how often search finds it among the first 10, next to what words alone
 * find. It runs on this computer and keeps only the numbers.
 */
import { h, clear } from '../ui/h';
import { icon } from '../ui/icons';
import { call, invoke } from '../core/call';
import { plural } from '../core/plural';
import { shortDate } from '../core/locale';

interface Scores {
  r1: number;
  r10: number;
  mrr: number;
}

interface SelfTest {
  headings: number;
  passages: number;
  model?: string;
  keyword: Scores;
  meaning?: Scores;
  search: Scores;
  reranked: boolean;
  ranAt: string;
}

interface Status {
  headings: number;
  minimum: number;
  last: SelfTest | null;
}

/** The result in a sentence, with words alone beside it and the date. */
function resultLines(r: SelfTest): HTMLElement[] {
  const found = Math.round(r.search.r10);
  const words = Math.round(r.keyword.r10);
  return [
    h('p', {}, plural(r.headings, { one: 'Finds the right section among the first 10 in {1}% of cases ({0} heading).', other: 'Finds the right section among the first 10 in {1}% of cases ({0} headings).' }, found)),
    h('p', { class: 'muted' }, r.model ? `Words alone: ${words}%. Tested on ${shortDate(r.ranAt)}.` : `Search by meaning is off, so this tested words alone. Tested on ${shortDate(r.ranAt)}.`),
  ];
}

/** The self-test's part of a library's advanced details. */
export function selfTestSection(libraryId: string): HTMLElement {
  const box = h('div', { class: 'library-self-test' }, h('p', { class: 'muted' }, 'Loading…'));
  const render = (status: Status) => {
    const result = h('div', {}, status.last ? resultLines(status.last) : []);
    if (status.headings < status.minimum) {
      clear(
        box,
        h('div', { class: 'section-title' }, 'Test the search'),
        result,
        h(
          'p',
          { class: 'muted' },
          plural(
            status.headings,
            { one: 'This library has {0} heading that says what its section is about; the test needs {1}.', other: 'This library has {0} headings that say what their section is about; the test needs {1}.' },
            status.minimum
          )
        )
      );
      return;
    }
    const button = h('button', { class: 'btn btn-secondary' }, icon('search', 15), 'Test the search');
    button.addEventListener('click', async () => {
      button.disabled = true;
      clear(result, h('p', { class: 'muted' }, 'Testing… this can take a few minutes.'));
      try {
        clear(result, resultLines(await call<SelfTest>('chat_library_self_test', { id: libraryId })));
      } catch {
        // Already shown.
        clear(result, status.last ? resultLines(status.last) : []);
      }
      button.disabled = false;
    });
    clear(
      box,
      h('div', { class: 'section-title' }, 'Test the search'),
      h('p', { class: 'muted' }, 'Each heading in the documents is asked as a question, and the test checks whether search finds its section. It runs on this computer and keeps only the numbers.'),
      button,
      result
    );
  };
  void invoke<Status>('chat_library_self_test_status', { id: libraryId })
    .then(render)
    .catch((e) => clear(box, h('p', { class: 'muted' }, String(e))));
  return box;
}
