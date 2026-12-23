/** A mode changed by key is never silent: the pill lights for a moment and a screen reader hears it. */
import { translate } from '../../core/i18n';
import { announce } from '../../ui/a11y';

export function sayMode(bar: HTMLElement, label: string): void {
  bar.querySelector('.mode-pill')?.classList.add('mode-said');
  announce(`${translate('Mode') ?? 'Mode'}: ${translate(label) ?? label}`);
}
