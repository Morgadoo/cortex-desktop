/**
 * Settings → Models → Model prices (change `agent-computer-ux`): what each cloud model costs, as
 * budgets count it. A model the catalog prices shows that price; a gateway's model takes its
 * maker's; one nobody prices is counted at a high estimate, and the person can enter its price
 * here (US dollars per million tokens), which then wins over the catalog's.
 */
import type { ModelPrice, ModelPriceView } from '../core/generated/ipc';
import { clear, h } from '../ui/h';
import { button, card } from '../ui/ui';
import { toast } from '../ui/overlay';
import { state } from '../core/state';
import { call, invoke, shown } from '../core/call';
import { priceLine } from './model-prices-model';

export async function modelPricesCard(): Promise<HTMLElement> {
  const list = h('div', { class: 'model-prices' });
  const cloud = state.models.filter((m) => !m.reference.startsWith('local/'));
  const draw = async () => {
    const views = await invoke<ModelPriceView[]>('chat_model_prices', { references: cloud.map((m) => m.reference) }).catch(() => [] as ModelPriceView[]);
    const rows = views
      .filter((v) => v.source !== 'here')
      .map((v) => {
        const model = cloud.find((m) => m.reference === v.reference);
        const input = h('input', { class: 'input small', type: 'number', min: '0', step: '0.01', 'aria-label': 'Input, $ per million tokens', placeholder: 'in', value: v.source === 'own' && v.price ? String(v.price.input) : '' });
        const output = h('input', { class: 'input small', type: 'number', min: '0', step: '0.01', 'aria-label': 'Output, $ per million tokens', placeholder: 'out', value: v.source === 'own' && v.price ? String(v.price.output) : '' });
        const cache = h('input', {
          class: 'input small',
          type: 'number',
          min: '0',
          step: 'any',
          'aria-label': 'Cached input, $ per million tokens (default: 10% of input)',
          placeholder: '10%',
          value: v.source === 'own' && v.price?.cacheRead != null ? String(v.price.cacheRead) : '',
        });
        const save = (price: ModelPrice | null) =>
          void call('chat_set_model_price', { reference: v.reference, price })
            .then(() => {
              toast('Saved.');
              void draw();
            })
            .catch(shown);
        return h(
          'div',
          { class: 'setting-row model-price' },
          h('div', {}, h('strong', {}, model ? `${model.providerLabel} · ${model.name}` : v.reference), h('small', { class: 'muted' }, priceLine(v))),
          h(
            'div',
            { class: 'model-price-edit' },
            input,
            output,
            cache,
            button({ size: 'sm', label: 'Save', onClick: () => save({ input: Number(input.value) || 0, output: Number(output.value) || 0, cacheRead: cache.value ? Number(cache.value) : undefined }) }),
            v.source === 'own' ? button({ size: 'sm', variant: 'subtle', label: 'Clear', onClick: () => save(null) }) : null
          )
        );
      });
    clear(list, rows.length ? rows : h('p', { class: 'muted' }, 'No cloud models are set up.'));
  };
  void draw();
  return card(
    h('h3', {}, 'Model prices'),
    h(
      'p',
      { class: 'muted' },
      'What budgets count for each cloud model, in dollars per million input and output tokens. A model behind a gateway takes its maker’s price; one nobody prices is counted at a high estimate until you enter its price.'
    ),
    list
  );
}
