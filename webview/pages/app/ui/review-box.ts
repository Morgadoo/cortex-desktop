/**
 * The "Para rever" box (roadmap R4.4, report 10 §6.2): what Cortex proposes and the person must
 * confirm before it counts, each with Accept, Edit and Decline. Generic, so the Hub's proposals
 * (R9.6) reuse it as the Decisions tab does; the caller says what accepting and declining do.
 * Item text is shown as text, never as markup.
 */
import { clear, h } from './h';
import { icon } from './icons';
import { button } from './ui';

/** One proposal in the box. */
export interface ReviewItem {
  id: string;
  text: string;
  /** A muted line under the text: who proposed it, when. */
  /** Text, or an element whose pieces are translated one by one (a byline and a date). */
  meta?: string | HTMLElement;
  /** A control beside the meta line, such as the source citation. */
  source?: HTMLElement | null;
}

export interface ReviewBoxOptions {
  title: string;
  /** One sentence saying what accepting does. */
  intro: string;
  items: readonly ReviewItem[];
  /** Accepts `item`, with the person's edit of its text when they made one. */
  onAccept: (item: ReviewItem, text?: string) => void;
  onDecline: (item: ReviewItem) => void;
}

/** The box, or nothing when there is nothing to review. */
export function reviewBox(opts: ReviewBoxOptions): HTMLElement | null {
  if (!opts.items.length) return null;
  const row = (item: ReviewItem): HTMLElement => {
    const body = h('div', { class: 'review-text' }, item.text);
    const actions = h('div', { class: 'review-actions' });
    const plain = () =>
      clear(
        actions,
        button({ variant: 'primary', size: 'sm', icon: 'check', label: 'Accept', onClick: () => opts.onAccept(item) }),
        button({ variant: 'secondary', size: 'sm', icon: 'edit', label: 'Edit', onClick: edit }),
        button({ variant: 'subtle', size: 'sm', label: 'Decline', onClick: () => opts.onDecline(item) })
      );
    const edit = () => {
      const field = h('input', { class: 'input small review-edit', value: item.text, 'aria-label': 'Edit before accepting' });
      field.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') opts.onAccept(item, field.value);
        if (e.key === 'Escape') {
          field.replaceWith(body);
          plain();
        }
      });
      body.replaceWith(field);
      clear(
        actions,
        button({ variant: 'primary', size: 'sm', icon: 'check', label: 'Accept', onClick: () => opts.onAccept(item, field.value) }),
        button({
          variant: 'subtle',
          size: 'sm',
          label: 'Cancel',
          onClick: () => {
            field.replaceWith(body);
            plain();
          },
        })
      );
      field.focus();
    };
    plain();
    return h('li', { class: 'review-item', 'data-review-id': item.id }, body, item.meta || item.source ? h('div', { class: 'review-meta muted' }, item.meta ?? '', item.source ?? null) : null, actions);
  };
  return h(
    'section',
    { class: 'review-box', 'aria-label': opts.title },
    h('div', { class: 'review-head' }, icon('sparkle', 16), h('h3', {}, opts.title), h('span', { class: 'tab-count' }, String(opts.items.length))),
    h('p', { class: 'muted' }, opts.intro),
    h('ul', { class: 'review-list' }, opts.items.map(row))
  );
}
