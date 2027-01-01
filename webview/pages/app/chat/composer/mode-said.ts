/** A mode changed by key is never silent: the pill lights for a moment and a screen reader hears it. */
import { translate } from '../../core/i18n';
import { announce } from '../../ui/a11y';

export function sayMode(bar: HTMLElement, label: string): void {
  const pill = bar.querySelector<HTMLElement>('.mode-pill');
  void pill?.offsetWidth; // Measured without its light first, so that the light starts again.
  pill?.classList.add('mode-said');
  pill?.addEventListener('animationend', () => pill.classList.remove('mode-said'), { once: true });
  announce(`${translate('Mode') ?? 'Mode'}: ${translate(label) ?? label}`);
}
