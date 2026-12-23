/** The words of a model's price in Settings → Models → Model prices, without the page. */
import type { ModelPriceView } from '../core/generated/ipc';
import { money as amount } from '../core/locale';

const money = (n: number) => amount(n, true);

/** One line: where the price comes from and what it is, per million tokens. */
export function priceLine(view: ModelPriceView): string {
  const p = view.price;
  switch (view.source) {
    case 'own':
      return p ? `Your price: ${money(p.input)} in, ${money(p.output)} out per million tokens` : 'Your price';
    case 'catalog':
      return p ? `Catalog price: ${money(p.input)} in, ${money(p.output)} out per million tokens` : 'Catalog price';
    case 'here':
      return 'Free: it runs on this computer';
    case 'unknown':
      return 'Unknown price: budgets count it at $15 in, $75 out per million tokens';
  }
}
