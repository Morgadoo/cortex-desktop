/**
 * How to get a free search key, for someone who has never used one: what it is, where to get it,
 * one field to paste it and a test that keeps it only if it works. Nothing is contacted before a
 * button is pressed.
 */
import { invoke } from '../../core/call';
import { h } from '../../ui/h';
import { button } from '../../ui/ui';
import type { SearchSettings } from './web-search';

/** Where an account is made and the key is shown. */
const SIGN_UP = 'https://app.tavily.com/home';
/** Where the free allowance is stated. */
const PRICES = 'https://www.tavily.com/pricing';

export function searchKeyGuide(done: (settings: SearchSettings) => void): HTMLElement {
  const key = h('input', { class: 'input', type: 'password', placeholder: 'tvly-…', 'aria-label': 'Search key' });
  const result = h('p', { class: 'muted', role: 'status' });
  const test = button({
    label: 'Test and use',
    variant: 'primary',
    onClick: async () => {
      if (!key.value.trim()) return void (result.textContent = 'Paste the key first.');
      test.disabled = true;
      result.textContent = 'Testing…';
      try {
        done(await invoke<SearchSettings>('chat_try_search_key', { key: key.value }));
        key.value = '';
        result.textContent = 'It works. Web searches now use Tavily.';
      } catch (error) {
        result.textContent = String(error);
        test.disabled = false;
      }
    },
  });
  return h(
    'section',
    { class: 'search-key-guide' },
    h('h4', {}, 'Get a free search key'),
    h('p', {}, 'A search key is a long password that lets Cortex use a search service for you. We suggest Tavily: at the time of writing it gives 1,000 searches a month free and asks for no bank card.'),
    h('p', {}, h('a', { href: PRICES, target: '_blank', rel: 'noopener noreferrer' }, "Check this on Tavily's page")),
    h(
      'ol',
      {},
      h('li', {}, h('span', {}, 'Create a free account on Tavily.'), ' ', button({ label: 'Open Tavily', size: 'sm', icon: 'globe', onClick: () => void window.open(SIGN_UP, '_blank', 'noopener') })),
      h('li', {}, 'Copy the key it shows. It starts with “tvly-”.'),
      h('li', {}, h('span', {}, 'Paste it here.'), h('div', { class: 'search-key-row' }, key, test))
    ),
    h('small', { class: 'muted' }, 'The test runs one search. From then on, your searches go to Tavily.'),
    result
  );
}
