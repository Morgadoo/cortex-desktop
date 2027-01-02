/** Ligações → Web search: the engine the assistant searches the web with. Moved from Settings (R2.8). */
import { h } from '../../ui/h';
import { toast } from '../../ui/overlay';
import { card } from '../../ui/ui';
import { call, invoke } from '../../core/call';
import { keyLeft } from '../../core/provider-save';
import { privateNow } from '../../chat/composer/private-badge';
import { searchKeyGuide } from './search-key-guide';

export interface SearchSettings {
  engine: 'auto' | 'searxng' | 'brave' | 'tavily';
  baseUrl: string;
  hasKey: boolean;
}

/** Which engine `web_search` uses: keyless by default, or SearXNG, Brave or Tavily. */
export async function searchCard(): Promise<HTMLElement> {
  let current = await invoke<SearchSettings>('chat_search_settings');
  const ENGINES: [SearchSettings['engine'], string, string][] = [
    [
      'auto',
      'Keyless (default)',
      'Reads Bing and DuckDuckGo pages with no account. They often refuse Cortex or send unrelated pages now; Cortex then asks Wikipedia, which covers facts but not news or prices. With Private on, Wikipedia is not asked.',
    ],
    ['searxng', 'SearXNG', 'Your own or a trusted instance; private and free. JSON output must be enabled on it.'],
    ['brave', 'Brave Search', 'Independent index; needs a Brave Search API key.'],
    ['tavily', 'Tavily', 'Made for AI agents; needs a Tavily API key.'],
  ];
  const engine = h(
    'select',
    { class: 'input' },
    ENGINES.map(([v, label]) => h('option', { value: v, selected: v === current.engine }, label))
  );
  const hint = h('small', { class: 'muted' });
  const baseUrl = h('input', { class: 'input', dir: 'ltr', value: current.baseUrl, placeholder: 'https://searx.example.org' });
  const key = h('input', { class: 'input', type: 'password', placeholder: current.hasKey ? 'Saved in the keychain' : 'API key' });
  const urlField = h('div', { class: 'field' }, h('label', { class: 'field-label' }, 'Instance address'), baseUrl);
  const keyField = h('div', { class: 'field' }, h('label', { class: 'field-label' }, 'API key'), key);
  const sync = () => {
    const v = engine.value as SearchSettings['engine'];
    hint.textContent = ENGINES.find((e) => e[0] === v)?.[2] ?? '';
    urlField.hidden = v !== 'searxng';
    keyField.hidden = v !== 'brave' && v !== 'tavily';
  };
  engine.addEventListener('change', sync);
  sync();
  const save = h('button', { class: 'btn btn-primary' }, 'Save');
  save.addEventListener('click', async () => {
    const had = current.hasKey;
    try {
      current = await call<SearchSettings>('chat_save_search_settings', { settings: { engine: engine.value, baseUrl: baseUrl.value, hasKey: current.hasKey }, key: key.value.trim() || null });
      key.value = '';
      key.placeholder = current.hasKey ? 'Saved in the keychain' : 'API key';
      const keyless = keyLeft(had, current.hasKey);
      if (keyless) return void toast(keyless);
      toast('Saved. If this search engine fails, the search without a key answers instead.');
    } catch {
      // Already shown.
    }
  });
  // Someone on Private is not invited to send searches to a service.
  const guide =
    current.engine === 'auto' && !(await privateNow())
      ? searchKeyGuide((saved) => {
          current = saved;
          engine.value = saved.engine;
          key.placeholder = 'Saved in the keychain';
          sync();
        })
      : null;
  return card(
    h('h3', {}, 'Web search'),
    h('p', { class: 'muted' }, 'The search engine the assistant uses.'),
    h('label', { class: 'field-label' }, 'Search engine'),
    engine,
    hint,
    urlField,
    keyField,
    h('div', { class: 'card-actions' }, save),
    guide
  );
}
